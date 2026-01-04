// =============================================================================
// Screen-Space Reflections Compute Shader
// =============================================================================
// Algorithm: View-Space Ray Marching with proper depth reconstruction
// Resolution: Half-res (configurable)
// Output: Rgba16Float (rgb = reflection color, a = confidence)
//
// Based on production SSR techniques:
// - View-space ray marching
// - Reconstruct view-space position at each step for accurate depth comparison
// - Binary search refinement for precise hit location
// - Conservative confidence with multiple fades

// =============================================================================
// Uniform Structures
// =============================================================================

struct SsrParams {
    inv_size: vec2<f32>,
    size: vec2<f32>,
    full_size: vec2<f32>,
    inv_full_size: vec2<f32>,
    max_steps: u32,
    max_distance: f32,
    stride: f32,
    stride_multiplier: f32,
    thickness: f32,
    ray_bias: f32,
    edge_fade_start: f32,
    edge_fade_end: f32,
    distance_fade_start: f32,
    distance_fade_end: f32,
    intensity: f32,
    binary_search_steps: u32,
}

struct Camera {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    inv_view: mat4x4<f32>,
    inv_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    near_far: vec4<f32>,
}

// =============================================================================
// Bind Groups
// =============================================================================

@group(0) @binding(0) var color_tex: texture_2d<f32>;
@group(0) @binding(1) var depth_tex: texture_depth_2d;
@group(0) @binding(2) var normal_tex: texture_2d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var point_sampler: sampler;

@group(1) @binding(0) var out_ssr: texture_storage_2d<rgba16float, write>;

@group(2) @binding(0) var<uniform> params: SsrParams;
@group(2) @binding(1) var<uniform> camera: Camera;

// =============================================================================
// Helper Functions
// =============================================================================

fn saturate(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }

fn safe_normalize(v: vec3<f32>) -> vec3<f32> {
    let len_sq = dot(v, v);
    if (len_sq < 1e-10) { return vec3<f32>(0.0, 0.0, 1.0); }
    return v * inverseSqrt(len_sq);
}

/// Reconstruct view-space position from UV and hardware depth.
fn reconstruct_view_pos(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    // WebGPU NDC: x,y in [-1,1], z in [0,1]
    let ndc = vec4<f32>(
        uv.x * 2.0 - 1.0,
        (1.0 - uv.y) * 2.0 - 1.0,  // Flip Y for WebGPU texture coordinates
        depth,
        1.0
    );
    let view_h = camera.inv_proj * ndc;
    return view_h.xyz / view_h.w;
}

/// Project view-space position to UV. Returns vec3(uv.x, uv.y, clip.w)
/// clip.w <= 0 means behind camera (invalid)
fn project_to_uv(view_pos: vec3<f32>) -> vec3<f32> {
    let clip = camera.projection * vec4<f32>(view_pos, 1.0);
    if (clip.w <= 1e-6) {
        return vec3<f32>(-1.0, -1.0, 0.0);  // Invalid
    }
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(
        ndc.x * 0.5 + 0.5,
        1.0 - (ndc.y * 0.5 + 0.5)  // Flip Y
    );
    return vec3<f32>(uv, clip.w);
}

/// Sample depth using textureLoad (nearest neighbor, integer coordinates)
fn depth_at_uv(uv: vec2<f32>) -> f32 {
    let tex_size = vec2<i32>(params.full_size);
    let px = clamp(i32(uv.x * f32(tex_size.x)), 0, tex_size.x - 1);
    let py = clamp(i32(uv.y * f32(tex_size.y)), 0, tex_size.y - 1);
    return textureLoad(depth_tex, vec2<i32>(px, py), 0);
}

/// Sample and decode world-space normal, transform to view-space
fn sample_view_normal(uv: vec2<f32>) -> vec3<f32> {
    let encoded = textureSampleLevel(normal_tex, point_sampler, uv, 0.0).xyz;
    let world_n = safe_normalize(encoded * 2.0 - 1.0);
    // Transform world normal to view space
    return safe_normalize((camera.view * vec4<f32>(world_n, 0.0)).xyz);
}

fn sample_color(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(color_tex, linear_sampler, uv, 0.0).rgb;
}

fn in_screen_bounds(uv: vec2<f32>) -> bool {
    return uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0;
}

/// Edge fade: 0 at screen edges, 1 in center
fn confidence_edge(uv: vec2<f32>) -> f32 {
    let edge_dist = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    return smoothstep(0.0, 0.1, edge_dist);
}

/// Distance fade: 1 at close range, 0 at max distance
fn confidence_distance(t: f32) -> f32 {
    return 1.0 - saturate(t / params.max_distance);
}

/// View angle fade: fade out at grazing angles
fn confidence_angle(n: vec3<f32>, view_pos: vec3<f32>) -> f32 {
    let v = safe_normalize(-view_pos);
    let ndotv = saturate(dot(n, v));
    return smoothstep(0.0, 0.2, ndotv);
}

// =============================================================================
// Binary Search Refinement
// =============================================================================

fn binary_refine(
    origin: vec3<f32>,
    dir: vec3<f32>,
    t_miss: f32,
    t_hit: f32
) -> vec2<f32> {
    var a = t_miss;
    var b = t_hit;
    var best_uv = vec2<f32>(0.0);

    for (var i = 0u; i < params.binary_search_steps; i++) {
        let mid = (a + b) * 0.5;
        let p = origin + dir * mid;
        let proj = project_to_uv(p);
        let uv = proj.xy;

        if (!in_screen_bounds(uv)) {
            a = mid;
            continue;
        }

        let scene_depth = depth_at_uv(uv);
        if (scene_depth >= 0.9999) {
            a = mid;
            continue;
        }

        let scene_pos = reconstruct_view_pos(uv, scene_depth);

        // Compare view-space Z (negated because camera looks down -Z)
        let ray_z = -p.z;
        let scene_z = -scene_pos.z;
        let dz = ray_z - scene_z;

        if (dz > 0.0) {
            // Ray behind surface - this is hit territory
            b = mid;
            best_uv = uv;
        } else {
            // Ray in front of surface - miss
            a = mid;
        }
    }

    return best_uv;
}

// =============================================================================
// Ray Marching
// =============================================================================

struct RayHit {
    hit: bool,
    uv: vec2<f32>,
    t: f32,
}

fn trace_ray(
    origin: vec3<f32>,
    dir: vec3<f32>,
) -> RayHit {
    var result = RayHit(false, vec2<f32>(0.0), 0.0);

    var stride = params.stride;
    var t = stride;
    var last_miss_t = 0.0;

    for (var i = 0u; i < params.max_steps; i++) {
        if (t > params.max_distance) {
            break;
        }

        let p = origin + dir * t;

        // Project to screen
        let proj = project_to_uv(p);
        let uv = proj.xy;

        // Check if off-screen or behind camera
        if (!in_screen_bounds(uv) || proj.z <= 0.0) {
            break;
        }

        // Sample scene depth at this UV
        let scene_depth = depth_at_uv(uv);

        // Skip sky/far plane
        if (scene_depth >= 0.9999) {
            last_miss_t = t;
            t += stride;
            stride *= params.stride_multiplier;
            continue;
        }

        // Reconstruct scene position in view space
        let scene_pos = reconstruct_view_pos(uv, scene_depth);

        // Compare view-space Z values (negated because camera looks down -Z)
        // ray_z and scene_z are positive distances from camera
        let ray_z = -p.z;
        let scene_z = -scene_pos.z;
        let dz = ray_z - scene_z;

        // Hit condition: ray is behind surface (dz > 0) but within thickness
        // Also require minimum distance to avoid self-intersection
        if (dz > 0.0 && dz < params.thickness && t > 0.5) {
            // Found a hit!
            var hit_uv = uv;

            // Binary search refinement
            if (params.binary_search_steps > 0u && last_miss_t > 0.0) {
                hit_uv = binary_refine(origin, dir, last_miss_t, t);
                if (!in_screen_bounds(hit_uv)) {
                    hit_uv = uv;
                }
            }

            result.hit = true;
            result.uv = hit_uv;
            result.t = t;
            return result;
        }

        last_miss_t = t;
        t += stride;
        stride *= params.stride_multiplier;
    }

    return result;
}

// =============================================================================
// Main Entry Point
// =============================================================================

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let out_size = vec2<u32>(params.size);

    if (gid.x >= out_size.x || gid.y >= out_size.y) {
        return;
    }

    let pixel = vec2<i32>(gid.xy);

    // UV at half-res pixel center
    let uv = (vec2<f32>(gid.xy) + 0.5) / vec2<f32>(params.size);

    // Sample depth
    let depth = depth_at_uv(uv);

    // Skip sky
    if (depth >= 0.9999 || depth <= 0.0001) {
        textureStore(out_ssr, pixel, vec4<f32>(0.0));
        return;
    }

    // Reconstruct view-space position
    let view_pos = reconstruct_view_pos(uv, depth);

    // Sample view-space normal
    let normal = sample_view_normal(uv);

    // View direction (from surface toward camera, in view space camera is at origin)
    let view_dir = safe_normalize(-view_pos);

    // Ensure normal faces camera
    var n = normal;
    if (dot(n, view_dir) < 0.0) {
        n = -n;
    }

    // Reflection direction
    let reflect_dir = safe_normalize(reflect(-view_dir, n));

    // Skip reflections pointing strongly toward camera (can't trace behind camera)
    // In view space, camera looks down -Z, so positive Z is behind
    // Only skip if reflection is almost entirely behind camera
    if (reflect_dir.z > 0.95) {
        textureStore(out_ssr, pixel, vec4<f32>(0.0));
        return;
    }

    // Compute N dot V - reject grazing angles entirely (causes artifacts)
    let v = safe_normalize(-view_pos);
    let ndotv = dot(n, v);
    if (ndotv < 0.4) {
        // Skip SSR at grazing angles - too unstable
        textureStore(out_ssr, pixel, vec4<f32>(0.0));
        return;
    }

    // Compute base confidence from view angle - aggressive fade
    let conf_angle = smoothstep(0.4, 0.7, ndotv);

    // Bias ray origin along normal to avoid self-intersection
    // Use larger bias at grazing angles and scale with distance from camera
    let dist_from_camera = length(view_pos);
    let bias = params.ray_bias * (1.0 + 5.0 * (1.0 - ndotv)) * max(1.0, dist_from_camera * 0.1);
    let ray_origin = view_pos + n * bias;

    // Trace the reflection ray
    let hit = trace_ray(ray_origin, reflect_dir);

    if (!hit.hit) {
        textureStore(out_ssr, pixel, vec4<f32>(0.0));
        return;
    }

    // Backface and grazing hit check: reject hits where surface doesn't face the ray properly
    let hit_normal = sample_view_normal(hit.uv);
    let hit_ndotr = dot(hit_normal, -reflect_dir);  // Should be positive and substantial
    if (hit_ndotr < 0.45) {
        // Hit surface is facing away or at grazing angle - unreliable
        textureStore(out_ssr, pixel, vec4<f32>(0.0));
        return;
    }

    // Reject hits too close to origin (self-reflection check)
    let uv_dist = length(hit.uv - uv);
    if (uv_dist < 0.01) {
        textureStore(out_ssr, pixel, vec4<f32>(0.0));
        return;
    }

    // Depth edge detection - reject or fade hits at object silhouettes
    let hit_depth = depth_at_uv(hit.uv);
    let edge_offset = params.inv_full_size * 2.0;  // 2 pixel offset
    let depth_left = depth_at_uv(hit.uv - vec2<f32>(edge_offset.x, 0.0));
    let depth_right = depth_at_uv(hit.uv + vec2<f32>(edge_offset.x, 0.0));
    let depth_up = depth_at_uv(hit.uv - vec2<f32>(0.0, edge_offset.y));
    let depth_down = depth_at_uv(hit.uv + vec2<f32>(0.0, edge_offset.y));
    let depth_variance = abs(depth_left - hit_depth) + abs(depth_right - hit_depth) +
                         abs(depth_up - hit_depth) + abs(depth_down - hit_depth);
    if (depth_variance > 0.02) {
        // At a strong depth edge/silhouette - unreliable
        textureStore(out_ssr, pixel, vec4<f32>(0.0));
        return;
    }
    // Soft fade for mild depth edges
    let depth_edge_fade = 1.0 - smoothstep(0.005, 0.02, depth_variance);

    // Sample reflected color
    let hit_color = sample_color(hit.uv);

    // Compute confidence
    let conf_edge = confidence_edge(hit.uv);
    let conf_dist = confidence_distance(hit.t);

    // Fade based on reflection direction - rays pointing toward horizon are less reliable
    // reflect_dir.z < 0 means pointing into scene, closer to 0 means more horizontal
    let reflect_z_fade = saturate(-reflect_dir.z * 2.0);  // Strong fade for horizontal rays

    // Fade based on hit angle - grazing hits are less reliable
    let hit_angle_fade = smoothstep(0.45, 0.7, hit_ndotr);

    let confidence = conf_angle * conf_edge * conf_dist * reflect_z_fade * hit_angle_fade * depth_edge_fade * params.intensity;

    textureStore(out_ssr, pixel, vec4<f32>(hit_color, saturate(confidence)));
}
