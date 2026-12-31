// Screen-Space Reflections - NDC Space Ray Marching
//
// - Linearly interpolate NDC coordinates (perspective-correct in screen space)
// - Compare distances in world units, so `thickness` is a world-space length
// - Clip rays to the screen, so every step samples visible geometry

// ============================================================================
// Uniform Structures
// ============================================================================

struct SsrParams {
    max_distance: f32,
    thickness: f32,
    max_steps: u32,
    refinement_steps: u32,

    roughness_threshold: f32,
    edge_fade_distance: f32,
    intensity: f32,
    // Not 0 in a frame with the marks of level water.
    has_marks: u32,

    // Which pixel of a block is traced, when there is one ray for several.
    traced_pixel: vec2<u32>,
    _padding_2: vec2<u32>,
}

struct CameraParams {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    inv_projection: mat4x4<f32>,
    camera_position: vec4<f32>,
    far_and_pad: vec4<f32>,
}

// ============================================================================
// Bindings
// ============================================================================

@group(0) @binding(0) var<uniform> params: SsrParams;
@group(0) @binding(1) var<uniform> camera: CameraParams;

@group(1) @binding(0) var gbuffer_depth: texture_depth_2d;
@group(1) @binding(1) var gbuffer_normal: texture_2d<f32>;
@group(1) @binding(2) var gbuffer_roughness: texture_2d<f32>;
@group(1) @binding(3) var gbuffer_sampler: sampler;
// Not 0 at a pixel of level water. Something else in a frame without: see `has_marks`.
@group(1) @binding(4) var water_marks: texture_2d<f32>;

@group(2) @binding(0) var hiz_pyramid: texture_2d<f32>;
@group(2) @binding(1) var hiz_sampler: sampler;

@group(3) @binding(0) var output_hit_uv: texture_storage_2d<rgba16float, write>;
@group(3) @binding(1) var output_mask: texture_storage_2d<rgba8unorm, write>;

// ============================================================================
// Helper Functions
// ============================================================================

fn ndc_to_uv(ndc_xy: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(ndc_xy.x * 0.5 + 0.5, 0.5 - ndc_xy.y * 0.5);
}

fn uv_to_ndc(uv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}

fn reconstruct_view_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = vec4<f32>(uv_to_ndc(uv), depth, 1.0);
    let view_pos = camera.inv_projection * ndc;
    return view_pos.xyz / view_pos.w;
}

/// Whether the camera draws in orthographic projection: its rays are parallel.
fn is_orthographic() -> bool {
    return camera.projection[3].w != 0.0;
}

/// The direction in view space from a place towards the camera that sees it: towards the
/// camera's position in perspective, and against the view of an orthographic camera, whose
/// rays are parallel and do not depend on how far back it stands (REQ-RND-058).
fn toward_viewer(view_pos: vec3<f32>) -> vec3<f32> {
    if is_orthographic() {
        return vec3<f32>(0.0, 0.0, 1.0);
    }
    return normalize(-view_pos);
}

/// How far a ray starts from its surface, so that it does not hit that surface. In perspective a
/// pixel covers more of the surface further away, so the offset grows with the distance. An
/// orthographic camera has the offset of a perspective camera of 60 degrees that sees the
/// same height, at every distance.
fn start_offset(view_pos: vec3<f32>) -> f32 {
    if is_orthographic() {
        let height = 2.0 / camera.projection[1].y;
        return max(0.02, 0.004 * height * 0.5 / tan(radians(30.0)));
    }
    return max(0.02, -view_pos.z * 0.004);
}

/// Converts a depth buffer value to the distance from the camera plane.
fn view_distance(depth: f32) -> f32 {
    let z = camera.inv_projection[2].z * depth + camera.inv_projection[3].z;
    let w = camera.inv_projection[2].w * depth + camera.inv_projection[3].w;
    return -z / w;
}

/// Shortens a ray so it ends where it leaves the screen or the depth range.
fn clip_ray_to_screen(ray_start: vec3<f32>, ray_end: vec3<f32>) -> vec3<f32> {
    let delta = ray_end - ray_start;
    let dir = select(delta, vec3<f32>(1e-6), abs(delta) < vec3<f32>(1e-6));
    let bounds = select(vec3<f32>(-1.0, -1.0, 0.0), vec3<f32>(1.0), dir > vec3<f32>(0.0));
    let t = (bounds - ray_start) / dir;
    return ray_start + delta * saturate(min(t.x, min(t.y, t.z)));
}

fn sample_depth(uv: vec2<f32>) -> f32 {
    let dims = textureDimensions(hiz_pyramid);
    let coord = vec2<i32>(uv * vec2<f32>(dims));
    let clamped = clamp(coord, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1));
    return textureLoad(hiz_pyramid, clamped, 0).r;
}

/// Folds a place on a square back to a direction (octahedral map).
fn oct_decode(place: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(place, 1.0 - abs(place.x) - abs(place.y));
    if v.z < 0.0 {
        let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
        v = vec3<f32>((1.0 - abs(v.yx)) * signs, v.z);
    }
    return normalize(v);
}

fn load_depth_at(uv: vec2<f32>) -> f32 {
    let dims = textureDimensions(gbuffer_depth);
    let coord = vec2<i32>(uv * vec2<f32>(dims));
    let clamped = clamp(coord, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1));
    return textureLoad(gbuffer_depth, clamped, 0);
}

fn load_normal_at(uv: vec2<f32>) -> vec3<f32> {
    let dims = textureDimensions(gbuffer_normal);
    let coord = vec2<i32>(uv * vec2<f32>(dims));
    let clamped = clamp(coord, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1));
    return oct_decode(textureLoad(gbuffer_normal, clamped, 0).xy);
}

fn calculate_edge_fade(uv: vec2<f32>) -> f32 {
    let edge = params.edge_fade_distance;
    let fade_x = smoothstep(0.0, edge, uv.x) * smoothstep(0.0, edge, 1.0 - uv.x);
    let fade_y = smoothstep(0.0, edge, uv.y) * smoothstep(0.0, edge, 1.0 - uv.y);
    return fade_x * fade_y;
}

// ============================================================================
// Ray Marching in NDC Space
// ============================================================================

struct RayMarchResult {
    hit: bool,
    uv: vec2<f32>,
    depth: f32,
    confidence: f32,
    // A near body hid the ray to its end: nobody knows what it met.
    is_lost: bool,
}

/// Whether a depth of the picture is of something farther away than a ray was when it went
/// into hiding.
fn is_beyond(depth: f32, hidden_since: f32) -> bool {
    return depth < 1.0 && view_distance(depth) > hidden_since;
}

/// How far beside the body that hides a ray the surface behind it is mirrored, in widths of
/// what is read there (`ssr_gather.wgsl`): at the outline itself half of that is the body.
const BESIDE_THE_BODY: f32 = 2.0;

/// The place on the screen that a ray mirrors which went through a surface while a body hid
/// it. At the first of the two places `between` the body is seen, at the second the surface.
/// The length of a ray on the screen grows evenly along it, and with it the width of what is
/// read.
fn beside_the_body(
    start: vec3<f32>,
    along: vec3<f32>,
    between: vec2<f32>,
    hidden_since: f32,
    roughness: f32,
) -> vec2<f32> {
    var hidden = between.x;
    var out = between.y;
    for (var i = 0u; i < params.refinement_steps; i = i + 1u) {
        let middle = (hidden + out) * 0.5;
        if is_beyond(sample_depth(ndc_to_uv((start + along * middle).xy)), hidden_since) {
            out = middle;
        } else {
            hidden = middle;
        }
    }
    let width = out * cone_spread(roughness) * IN_THE_SCENE;
    let away = ndc_to_uv((start + along * min(out + width * BESIDE_THE_BODY, 1.0)).xy);
    // Something else may be seen there.
    let is_there = is_beyond(sample_depth(away), hidden_since);
    return select(ndc_to_uv((start + along * out).xy), away, is_there);
}

fn trace_ray(
    ray_start_ndc: vec3<f32>,
    ray_end_ndc: vec3<f32>,
    reflect_dir: vec3<f32>,
    tex_size: vec2<f32>,
    roughness: f32,
) -> RayMarchResult {
    var result: RayMarchResult;
    result.hit = false;
    result.uv = vec2<f32>(0.0);
    result.depth = 0.0;
    result.confidence = 0.0;
    result.is_lost = false;

    let start_uv = ndc_to_uv(ray_start_ndc.xy);
    let end_uv = ndc_to_uv(ray_end_ndc.xy);

    // Calculate screen-space distance
    let delta_px = (end_uv - start_uv) * tex_size;
    let pixel_length = max(abs(delta_px.x), abs(delta_px.y));

    if pixel_length < 1.0 {
        return result;
    }

    // Step count = pixel distance, capped
    let step_count = min(u32(ceil(pixel_length)), params.max_steps);
    let inv_steps = 1.0 / f32(step_count);

    // Ray direction in NDC
    let ray_dir_ndc = ray_end_ndc - ray_start_ndc;

    var prev_t = 0.0;
    var prev_behind = false;
    // How far from the camera the ray was when it went behind what hides it now.
    var hidden_since = 0.0;
    var is_by_a_body = false;

    for (var i = 1u; i <= step_count; i = i + 1u) {
        let t = f32(i) * inv_steps;
        let ray_ndc = ray_start_ndc + ray_dir_ndc * t;
        let scene_depth = sample_depth(ndc_to_uv(ray_ndc.xy));

        // Candidate hit: this step took the ray from in front of the visible
        // surface to behind it. Sky pixels are never hit.
        let scene_distance = view_distance(scene_depth);
        let is_behind = scene_depth < 1.0 && view_distance(ray_ndc.z) > scene_distance;
        if is_behind && !prev_behind {
            // Binary search for the point where the ray goes behind the surface
            var lo_t = prev_t;
            var hi_t = t;
            for (var j = 0u; j < params.refinement_steps; j = j + 1u) {
                let mid_t = (lo_t + hi_t) * 0.5;
                let mid_ndc = ray_start_ndc + ray_dir_ndc * mid_t;
                let mid_scene = view_distance(sample_depth(ndc_to_uv(mid_ndc.xy)));
                if view_distance(mid_ndc.z) > mid_scene {
                    hi_t = mid_t;
                } else {
                    lo_t = mid_t;
                }
            }

            let hit_ndc = ray_start_ndc + ray_dir_ndc * hi_t;
            let hit_uv = ndc_to_uv(hit_ndc.xy);
            let hit_depth = sample_depth(hit_uv);
            let gap = view_distance(hit_ndc.z) - view_distance(hit_depth);

            // Reject rays that slipped behind an object, and surfaces that
            // face away from the ray, since their visible side is not reflected.
            if gap < params.thickness && dot(load_normal_at(hit_uv), reflect_dir) < 0.0 {
                result.hit = true;
                result.uv = hit_uv;
                result.depth = hit_depth;
                break;
            }
            hidden_since = view_distance(hit_ndc.z);
            is_by_a_body = view_distance(hit_depth) < MUCH_NEARER * hidden_since;
        } else if is_behind && scene_distance > hidden_since {
            // The ray went behind something nearer, and what is seen here is farther away
            // than the ray was then: it went through this surface while it was hidden
            // (REQ-RND-174).
            let between = vec2<f32>(prev_t, t);
            let uv = beside_the_body(ray_start_ndc, ray_dir_ndc, between, hidden_since, roughness);
            if dot(load_normal_at(uv), reflect_dir) < 0.0 {
                result.hit = true;
                result.uv = uv;
                result.depth = sample_depth(uv);
                break;
            }
        }

        prev_t = t;
        prev_behind = is_behind;
    }

    result.is_lost = !result.hit && prev_behind && is_by_a_body;

    // Calculate confidence
    if result.hit {
        result.confidence = calculate_edge_fade(result.uv);

        let screen_travel = length(result.uv - start_uv);
        let distance_fade = 1.0 - smoothstep(0.5, 1.0, screen_travel);
        result.confidence *= distance_fade;

        result.confidence *= params.intensity;
    }

    return result;
}

// ============================================================================
// Main Compute Shader
// ============================================================================

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let output_size = textureDimensions(output_hit_uv);

    if global_id.x >= output_size.x || global_id.y >= output_size.y {
        return;
    }

    let pixel = vec2<i32>(global_id.xy);
    let full_size = textureDimensions(gbuffer_depth);
    let block = full_size / output_size;
    let traced = min(global_id.xy * block + params.traced_pixel, full_size - vec2<u32>(1u));
    let uv = (vec2<f32>(traced) + 0.5) / vec2<f32>(full_size);

    // Sample GBuffer
    let depth = load_depth_at(uv);
    let normals = textureLoad(gbuffer_normal, vec2<i32>(traced), 0);
    let reflectance = textureSampleLevel(gbuffer_roughness, gbuffer_sampler, uv, 0.0);
    let mirror = mirror_of(normals, reflectance);
    let normal_raw = oct_decode(mirror.xy);
    let roughness = mirror.z;

    // Early out for sky/background
    if depth >= 1.0 {
        textureStore(output_hit_uv, pixel, vec4<f32>(0.0));
        textureStore(output_mask, pixel, vec4<f32>(0.0));
        return;
    }

    // Early out for rough surfaces. The roughness is that of what mirrors (`mirror_of`):
    // the surface, or its clear coat. At the limit itself a surface has no reflection left, but
    // its rays count for the smoother ones beside it.
    // Level water has its mirror already, whatever the limit.
    let is_water = params.has_marks != 0u && textureLoad(water_marks, traced, 0).r > 0.0;
    if roughness > params.roughness_threshold || is_water {
        textureStore(output_hit_uv, pixel, vec4<f32>(0.0));
        textureStore(output_mask, pixel, vec4<f32>(0.0));
        return;
    }

    // View-space normal and position
    let normal_vs = normalize(normal_raw);
    let view_pos = reconstruct_view_position(uv, depth);

    // Reflection direction
    let view_dir = toward_viewer(view_pos);
    let reflect_dir = reflect(-view_dir, normal_vs);

    let ray_start_vs = view_pos + normal_vs * start_offset(view_pos);
    let ray_end_vs = ray_start_vs + reflect_dir * params.max_distance;

    // Project to clip space
    let start_clip = camera.projection * vec4<f32>(ray_start_vs, 1.0);
    let end_clip = camera.projection * vec4<f32>(ray_end_vs, 1.0);

    // Check if start is behind camera
    if start_clip.w <= 0.0 {
        textureStore(output_hit_uv, pixel, vec4<f32>(0.0));
        textureStore(output_mask, pixel, vec4<f32>(0.0));
        return;
    }

    // Convert to NDC
    let ray_start_ndc = start_clip.xyz / start_clip.w;

    // Handle end point behind camera
    var ray_end_ndc: vec3<f32>;
    if end_clip.w <= 0.001 {
        // Clip to near plane
        let t = (start_clip.w - 0.01) / (start_clip.w - end_clip.w);
        let clipped = mix(start_clip, end_clip, clamp(t, 0.0, 0.99));
        ray_end_ndc = clipped.xyz / clipped.w;
    } else {
        ray_end_ndc = end_clip.xyz / end_clip.w;
    }

    ray_end_ndc = clip_ray_to_screen(ray_start_ndc, ray_end_ndc);

    // Get texture size
    let tex_size = vec2<f32>(textureDimensions(hiz_pyramid));

    // Trace ray
    var result = trace_ray(ray_start_ndc, ray_end_ndc, reflect_dir, tex_size, roughness);

    // The fade towards the limit of roughness is the resolve's (`reflection_of`), with
    // the roughness that it resolves for.

    // Store results. The alpha of the mask is 1 for a ray that has an answer. A lost one has
    // none, as if it had not been sent: the rays beside it answer for it (REQ-RND-174).
    textureStore(output_hit_uv, pixel, vec4<f32>(result.uv, result.depth, 0.0));
    textureStore(output_mask, pixel, vec4<f32>(result.confidence, 0.0, 0.0, select(1.0, 0.0, result.is_lost)));
}
