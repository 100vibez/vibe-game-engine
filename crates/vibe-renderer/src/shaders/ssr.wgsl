// =============================================================================
// Screen-Space Reflections Compute Shader
// =============================================================================
// Algorithm: View-Space Linear Ray Marching with Binary Search Refinement
// Resolution: Half-res (configurable)
// Output: Rgba16Float (rgb = reflection color, a = confidence)
//
// Key improvements:
// - View-space marching (simpler, less matrix multiplies)
// - Binary search refinement (2-4 steps for precise hit location)
// - Linear depth comparison (proper intersection testing)
// - Conservative confidence with multiple fades
// - Self-intersection bias
//
// References:
// - https://zznewclear13.github.io/posts/screen-space-reflection-en/
// - https://gpuopen.com/fidelityfx-sssr/

// =============================================================================
// Uniform Structures
// =============================================================================

struct SsrParams {
    // vec4 0: Resolution (half-res)
    inv_size: vec2<f32>,           // 1/width, 1/height
    size: vec2<f32>,               // width, height

    // vec4 1: Full resolution
    full_size: vec2<f32>,          // Full width, height
    inv_full_size: vec2<f32>,      // 1/full_width, 1/full_height

    // vec4 2: Ray marching params
    max_steps: u32,                // Maximum ray march steps
    max_distance: f32,             // Maximum ray distance (view-space units)
    stride: f32,                   // Initial ray stride
    stride_multiplier: f32,        // Stride growth factor

    // vec4 3: Thickness and bias
    thickness: f32,                // Depth intersection thickness
    ray_bias: f32,                 // Ray origin offset along normal
    edge_fade_start: f32,          // Screen edge fade start
    edge_fade_end: f32,            // Screen edge fade end

    // vec4 4: Distance fade and intensity
    distance_fade_start: f32,      // Distance fade start
    distance_fade_end: f32,        // Distance fade end
    intensity: f32,                // Reflection intensity
    binary_search_steps: u32,      // Binary search refinement steps (2-4)
}

struct Camera {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    inv_view: mat4x4<f32>,
    inv_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,    // xyz = position, w = unused
    near_far: vec4<f32>,           // x = near, y = far
}

// =============================================================================
// Bind Groups
// =============================================================================

// Group 0: Input textures
@group(0) @binding(0) var color_tex: texture_2d<f32>;      // HDR scene color
@group(0) @binding(1) var depth_tex: texture_2d<f32>;      // Hardware depth [0,1]
@group(0) @binding(2) var normal_tex: texture_2d<f32>;     // View-space normals
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var point_sampler: sampler;

// Group 1: Output
@group(1) @binding(0) var out_ssr: texture_storage_2d<rgba16float, write>;

// Group 2: Uniforms
@group(2) @binding(0) var<uniform> params: SsrParams;
@group(2) @binding(1) var<uniform> camera: Camera;

// =============================================================================
// Constants
// =============================================================================

const PI: f32 = 3.14159265359;
const EPSILON: f32 = 0.0001;

// =============================================================================
// Depth Utilities
// =============================================================================

/// Converts hardware depth [0,1] to linear view-space Z (positive, away from camera).
fn linearize_depth(depth: f32) -> f32 {
    let near = camera.near_far.x;
    let far = camera.near_far.y;
    // Reverse-Z: depth 0 = far, depth 1 = near (common in modern engines)
    // But WebGPU uses depth 0 = near, depth 1 = far
    // Standard perspective: z_linear = near * far / (far - depth * (far - near))
    return (near * far) / (far - depth * (far - near));
}

/// Converts linear view-space Z to hardware depth [0,1].
fn depth_from_linear(linear_z: f32) -> f32 {
    let near = camera.near_far.x;
    let far = camera.near_far.y;
    // Inverse of linearize_depth
    return (far - near * far / linear_z) / (far - near);
}

// =============================================================================
// Space Conversions
// =============================================================================

/// Reconstructs view-space position from UV and hardware depth.
fn reconstruct_view_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    // Convert UV [0,1] to NDC [-1,1]
    let ndc = vec4<f32>(
        uv.x * 2.0 - 1.0,
        (1.0 - uv.y) * 2.0 - 1.0,  // Flip Y for WebGPU
        depth,
        1.0
    );

    // Transform from clip space to view space
    let view_h = camera.inv_proj * ndc;
    return view_h.xyz / view_h.w;
}

/// Projects view-space position to screen UV and hardware depth.
fn project_to_screen(view_pos: vec3<f32>) -> vec3<f32> {
    let clip = camera.projection * vec4<f32>(view_pos, 1.0);
    let ndc = clip.xyz / clip.w;

    // Convert NDC to UV
    let uv = vec2<f32>(
        ndc.x * 0.5 + 0.5,
        1.0 - (ndc.y * 0.5 + 0.5)  // Flip Y for WebGPU
    );

    return vec3<f32>(uv, ndc.z);
}

/// Transforms world-space normal to view-space.
fn world_to_view_normal(world_normal: vec3<f32>) -> vec3<f32> {
    // Use the upper 3x3 of view matrix (rotation only)
    return normalize((camera.view * vec4<f32>(world_normal, 0.0)).xyz);
}

// =============================================================================
// Helper Functions
// =============================================================================

/// Checks if UV is within screen bounds with margin.
fn in_screen_bounds(uv: vec2<f32>) -> bool {
    return uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
}

/// Calculates edge fade based on UV distance from screen edge.
/// Returns 0 at edges, 1 in center.
fn calculate_edge_fade(uv: vec2<f32>) -> f32 {
    let edge_dist = min(
        min(uv.x, 1.0 - uv.x),
        min(uv.y, 1.0 - uv.y)
    );

    // Fade from edge (0) to center (1)
    let fade_start = 1.0 - params.edge_fade_end;   // Close to edge
    let fade_end = 1.0 - params.edge_fade_start;   // Further from edge

    if (fade_end <= fade_start + EPSILON) {
        return select(0.0, 1.0, edge_dist >= fade_start);
    }

    return saturate((edge_dist - fade_start) / (fade_end - fade_start));
}

/// Calculates distance fade based on ray travel distance.
/// Returns 1 for close rays, 0 for distant rays.
fn calculate_distance_fade(distance: f32) -> f32 {
    if (params.distance_fade_end <= params.distance_fade_start + EPSILON) {
        return select(0.0, 1.0, distance <= params.distance_fade_start);
    }

    return saturate(1.0 - (distance - params.distance_fade_start) /
                          (params.distance_fade_end - params.distance_fade_start));
}

/// Calculates fade for grazing angles (view angle relative to normal).
/// Grazing reflections are less reliable.
fn calculate_grazing_fade(view_dir: vec3<f32>, normal: vec3<f32>) -> f32 {
    let NdotV = abs(dot(normal, -view_dir));
    // Fade out reflections at grazing angles (NdotV close to 0)
    return saturate(NdotV * 4.0);  // Aggressive fade for grazing
}

/// Samples depth at UV coordinates.
fn sample_depth(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(depth_tex, point_sampler, uv, 0.0).r;
}

/// Samples normal at UV coordinates and converts to view space.
fn sample_view_normal(uv: vec2<f32>) -> vec3<f32> {
    let world_n = textureSampleLevel(normal_tex, point_sampler, uv, 0.0).xyz;
    // Normals are stored in [0,1], convert to [-1,1]
    let world_normal = normalize(world_n * 2.0 - 1.0);
    return world_to_view_normal(world_normal);
}

/// Samples color at UV coordinates.
fn sample_color(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(color_tex, linear_sampler, uv, 0.0).rgb;
}

// =============================================================================
// Ray Marching
// =============================================================================

struct RayHit {
    hit: bool,
    uv: vec2<f32>,
    confidence: f32,
    view_z: f32,
}

/// Performs binary search refinement between last miss and first hit.
/// Returns refined UV and depth.
fn binary_search_refine(
    ray_origin: vec3<f32>,
    ray_dir: vec3<f32>,
    t_miss: f32,
    t_hit: f32,
    steps: u32
) -> vec3<f32> {
    var t_lo = t_miss;
    var t_hi = t_hit;

    for (var i = 0u; i < steps; i++) {
        let t_mid = (t_lo + t_hi) * 0.5;
        let ray_pos = ray_origin + ray_dir * t_mid;
        let screen = project_to_screen(ray_pos);

        if (!in_screen_bounds(screen.xy)) {
            break;
        }

        let scene_depth = sample_depth(screen.xy);
        let depth_diff = screen.z - scene_depth;

        if (depth_diff > 0.0) {
            // Ray is behind surface, search closer
            t_hi = t_mid;
        } else {
            // Ray is in front of surface, search further
            t_lo = t_mid;
        }
    }

    // Return the refined position
    let t_final = (t_lo + t_hi) * 0.5;
    let final_pos = ray_origin + ray_dir * t_final;
    return project_to_screen(final_pos);
}

/// Linear ray march in view space with screen-space depth testing.
fn trace_ray(
    ray_origin: vec3<f32>,
    ray_dir: vec3<f32>,
    view_dir: vec3<f32>,
    normal: vec3<f32>
) -> RayHit {
    var result = RayHit(false, vec2<f32>(0.0), 0.0, 0.0);

    var step_size = params.stride;
    var t = step_size;  // Start after bias
    var prev_t = 0.0;

    for (var i = 0u; i < params.max_steps; i++) {
        // Check distance limit
        if (t > params.max_distance) {
            break;
        }

        // Calculate ray position in view space
        let ray_pos = ray_origin + ray_dir * t;

        // Skip if behind camera (positive Z is away from camera in view space)
        if (ray_pos.z <= camera.near_far.x) {
            prev_t = t;
            t += step_size;
            step_size *= params.stride_multiplier;
            continue;
        }

        // Project to screen
        let screen = project_to_screen(ray_pos);

        // Check screen bounds
        if (!in_screen_bounds(screen.xy)) {
            break;
        }

        // Sample scene depth at screen position
        let scene_depth = sample_depth(screen.xy);

        // Skip sky pixels (depth at far plane)
        if (scene_depth >= 1.0 - EPSILON || scene_depth <= EPSILON) {
            prev_t = t;
            t += step_size;
            step_size *= params.stride_multiplier;
            continue;
        }

        // Convert to linear depth for proper comparison
        let ray_linear_z = ray_pos.z;
        let scene_linear_z = linearize_depth(scene_depth);

        // Hit test: ray depth vs scene depth with thickness
        // In view space, larger Z = further from camera
        let depth_diff = ray_linear_z - scene_linear_z;

        // Check if we crossed the surface (went behind it)
        if (depth_diff > 0.0 && depth_diff < params.thickness) {
            // We hit something! Apply binary search refinement
            var final_screen = screen;

            if (params.binary_search_steps > 0u && prev_t > 0.0) {
                final_screen = binary_search_refine(
                    ray_origin,
                    ray_dir,
                    prev_t,
                    t,
                    params.binary_search_steps
                );
            }

            // Re-check bounds after refinement
            if (!in_screen_bounds(final_screen.xy)) {
                break;
            }

            // Calculate confidence based on various factors
            let edge_fade = calculate_edge_fade(final_screen.xy);
            let dist_fade = calculate_distance_fade(t);
            let grazing_fade = calculate_grazing_fade(view_dir, normal);

            // Thickness confidence: closer to surface = more confident
            let thickness_fade = 1.0 - saturate(depth_diff / params.thickness);

            // Combine all fades conservatively
            let confidence = edge_fade * dist_fade * grazing_fade * thickness_fade * params.intensity;

            result.hit = true;
            result.uv = final_screen.xy;
            result.confidence = confidence;
            result.view_z = ray_linear_z;

            return result;
        }

        // Adaptive step size - larger steps for distant rays
        prev_t = t;
        t += step_size;
        step_size *= params.stride_multiplier;
    }

    return result;
}

// =============================================================================
// Main Entry Point
// =============================================================================

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let output_size = vec2<u32>(params.size);

    // Bounds check
    if (gid.x >= output_size.x || gid.y >= output_size.y) {
        return;
    }

    let pixel = vec2<i32>(gid.xy);

    // Calculate UV in output resolution (half-res)
    let uv = (vec2<f32>(pixel) + 0.5) * params.inv_size;

    // Sample depth at this pixel
    let depth = sample_depth(uv);

    // Skip sky pixels (depth at far plane)
    if (depth >= 1.0 - EPSILON || depth <= EPSILON) {
        textureStore(out_ssr, pixel, vec4<f32>(0.0, 0.0, 0.0, 0.0));
        return;
    }

    // Get view-space normal
    let normal = sample_view_normal(uv);

    // Reconstruct view-space position
    let view_pos = reconstruct_view_position(uv, depth);

    // View direction in view space (from origin to surface, already normalized by definition)
    // In view space, camera is at origin, so view_dir = normalize(view_pos)
    let view_dir = normalize(view_pos);

    // Calculate reflection direction in view space
    let reflect_dir = reflect(view_dir, normal);

    // Skip reflections pointing toward camera (would hit nothing)
    // In view space, camera is at origin, so if reflect_dir.z < 0, it points toward camera
    if (reflect_dir.z < 0.0) {
        textureStore(out_ssr, pixel, vec4<f32>(0.0, 0.0, 0.0, 0.0));
        return;
    }

    // Offset ray origin along normal to avoid self-intersection
    let ray_origin = view_pos + normal * params.ray_bias;

    // Trace the ray
    let hit = trace_ray(ray_origin, reflect_dir, view_dir, normal);

    // Output result
    var result = vec4<f32>(0.0, 0.0, 0.0, 0.0);

    if (hit.hit) {
        // Sample color at hit location
        let hit_color = sample_color(hit.uv);
        result = vec4<f32>(hit_color, hit.confidence);
    }

    textureStore(out_ssr, pixel, result);
}
