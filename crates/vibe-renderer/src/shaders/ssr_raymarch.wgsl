// Screen-Space Reflections - NDC Space Ray Marching
//
// Simplified approach following Bevy more closely:
// - Linearly interpolate NDC coordinates
// - Use 1/z for depth comparison (linear in view space)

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
    jitter_x: f32,

    jitter_y: f32,
    frame_index: u32,
    resolution_scale: f32,
    _padding: f32,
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

fn sample_depth(uv: vec2<f32>) -> f32 {
    let dims = textureDimensions(hiz_pyramid);
    let coord = vec2<i32>(uv * vec2<f32>(dims));
    let clamped = clamp(coord, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1));
    return textureLoad(hiz_pyramid, clamped, 0).r;
}

fn load_depth_at(uv: vec2<f32>) -> f32 {
    let dims = textureDimensions(gbuffer_depth);
    let coord = vec2<i32>(uv * vec2<f32>(dims));
    let clamped = clamp(coord, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1));
    return textureLoad(gbuffer_depth, clamped, 0);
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
}

fn trace_ray(
    ray_start_ndc: vec3<f32>,
    ray_end_ndc: vec3<f32>,
    tex_size: vec2<f32>,
) -> RayMarchResult {
    var result: RayMarchResult;
    result.hit = false;
    result.uv = vec2<f32>(0.0);
    result.depth = 0.0;
    result.confidence = 0.0;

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

    // Thickness for hit detection in 1/z space
    let thickness = params.thickness;

    var prev_t = 0.0;

    for (var i = 1u; i <= step_count; i = i + 1u) {
        let t = f32(i) * inv_steps;

        // Linearly interpolate NDC position
        let ray_ndc = ray_start_ndc + ray_dir_ndc * t;
        let uv = ndc_to_uv(ray_ndc.xy);

        // Check bounds
        if uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 {
            break;
        }
        if ray_ndc.z < 0.0 || ray_ndc.z > 1.0 {
            break;
        }

        // Sample scene depth
        let scene_depth = sample_depth(uv);

        // Use 1/z for comparison (linear depth space)
        // Higher 1/z = closer to camera
        let ray_inv_z = 1.0 / max(ray_ndc.z, 0.0001);
        let scene_inv_z = 1.0 / max(scene_depth, 0.0001);

        // Distance: positive = ray in front, negative = ray behind
        let distance = scene_inv_z - ray_inv_z;

        // Hit when ray goes behind surface (distance becomes negative)
        // but not too far behind
        if distance < 0.0 && distance > -thickness {
            result.hit = true;
            result.uv = uv;
            result.depth = scene_depth;

            // Binary search refinement
            var lo_t = prev_t;
            var hi_t = t;

            for (var j = 0u; j < params.refinement_steps; j = j + 1u) {
                let mid_t = (lo_t + hi_t) * 0.5;
                let mid_ndc = ray_start_ndc + ray_dir_ndc * mid_t;
                let mid_uv = ndc_to_uv(mid_ndc.xy);

                if mid_uv.x < 0.0 || mid_uv.x > 1.0 || mid_uv.y < 0.0 || mid_uv.y > 1.0 {
                    break;
                }

                let mid_scene_depth = sample_depth(mid_uv);
                let mid_ray_inv_z = 1.0 / max(mid_ndc.z, 0.0001);
                let mid_scene_inv_z = 1.0 / max(mid_scene_depth, 0.0001);
                let mid_dist = mid_scene_inv_z - mid_ray_inv_z;

                if mid_dist < 0.0 && mid_dist > -thickness {
                    hi_t = mid_t;
                    result.uv = mid_uv;
                    result.depth = mid_scene_depth;
                } else {
                    lo_t = mid_t;
                }
            }

            break;
        }

        prev_t = t;
    }

    // Calculate confidence
    if result.hit {
        result.confidence = calculate_edge_fade(result.uv);

        let screen_travel = length(result.uv - start_uv);
        let distance_fade = 1.0 - saturate(screen_travel * 2.0);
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
    let uv = (vec2<f32>(global_id.xy) + 0.5) / vec2<f32>(output_size);

    // Sample GBuffer
    let depth = load_depth_at(uv);
    let normal_raw = textureSampleLevel(gbuffer_normal, gbuffer_sampler, uv, 0.0).xyz;
    let roughness = textureSampleLevel(gbuffer_roughness, gbuffer_sampler, uv, 0.0).r;

    // Early out for sky/background
    if depth >= 1.0 {
        textureStore(output_hit_uv, pixel, vec4<f32>(0.0));
        textureStore(output_mask, pixel, vec4<f32>(0.0));
        return;
    }

    // Early out for rough surfaces
    if roughness > params.roughness_threshold {
        textureStore(output_hit_uv, pixel, vec4<f32>(0.0));
        textureStore(output_mask, pixel, vec4<f32>(0.0));
        return;
    }

    // View-space normal and position
    let normal_vs = normalize(normal_raw);
    let view_pos = reconstruct_view_position(uv, depth);

    // Reflection direction
    let view_dir = normalize(-view_pos);
    let reflect_dir = reflect(-view_dir, normal_vs);

    // Ray start with offset to avoid self-intersection
    let ray_start_vs = view_pos + normal_vs * 0.02;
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

    // Get texture size
    let tex_size = vec2<f32>(textureDimensions(hiz_pyramid));

    // Trace ray
    let result = trace_ray(ray_start_ndc, ray_end_ndc, tex_size);

    // Store results
    textureStore(output_hit_uv, pixel, vec4<f32>(result.uv, result.depth, 0.0));
    textureStore(output_mask, pixel, vec4<f32>(result.confidence, 0.0, 0.0, 1.0));
}
