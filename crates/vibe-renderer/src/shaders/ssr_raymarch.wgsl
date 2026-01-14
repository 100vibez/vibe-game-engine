// Screen-Space Reflections - HiZ Ray Marching Compute Shader
//
// Uses hierarchical-Z traversal for efficient screen-space ray tracing.
// Outputs hit UV coordinates and confidence mask for the resolve pass.

// ============================================================================
// Constants
// ============================================================================

const PI: f32 = 3.14159265359;
const MAX_HIZ_MIPS: u32 = 12u;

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
    camera_position: vec3<f32>,
    near: f32,
    far: f32,
    _padding: vec3<f32>,
}

// ============================================================================
// Bindings
// ============================================================================

@group(0) @binding(0) var<uniform> params: SsrParams;
@group(0) @binding(1) var<uniform> camera: CameraParams;

// GBuffer inputs
@group(1) @binding(0) var gbuffer_depth: texture_2d<f32>;
@group(1) @binding(1) var gbuffer_normal: texture_2d<f32>;
@group(1) @binding(2) var gbuffer_roughness: texture_2d<f32>;
@group(1) @binding(3) var gbuffer_sampler: sampler;

// HiZ pyramid
@group(2) @binding(0) var hiz_pyramid: texture_2d<f32>;
@group(2) @binding(1) var hiz_sampler: sampler;

// Output textures (storage)
@group(3) @binding(0) var output_hit_uv: texture_storage_2d<rg16float, write>;
@group(3) @binding(1) var output_mask: texture_storage_2d<r8unorm, write>;

// ============================================================================
// Helper Functions
// ============================================================================

/// Reconstructs view-space position from depth and UV.
fn reconstruct_view_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    // Convert UV to clip space
    let clip = vec4<f32>(uv * 2.0 - 1.0, depth, 1.0);
    // Flip Y for WebGPU convention
    let clip_corrected = vec4<f32>(clip.x, -clip.y, clip.z, clip.w);

    // Unproject to view space
    let view_pos = camera.inv_projection * clip_corrected;
    return view_pos.xyz / view_pos.w;
}

/// Projects view-space position to screen UV.
fn project_to_uv(view_pos: vec3<f32>) -> vec3<f32> {
    let clip = camera.projection * vec4<f32>(view_pos, 1.0);
    let ndc = clip.xyz / clip.w;

    // Convert from NDC to UV
    let uv = vec2<f32>(
        ndc.x * 0.5 + 0.5,
        -ndc.y * 0.5 + 0.5
    );

    return vec3<f32>(uv, ndc.z);
}

/// Samples the HiZ pyramid at a specific mip level.
fn sample_hiz(uv: vec2<f32>, mip: f32) -> f32 {
    return textureSampleLevel(hiz_pyramid, hiz_sampler, uv, mip).r;
}

/// Calculates edge fade factor to avoid artifacts at screen borders.
fn calculate_edge_fade(uv: vec2<f32>) -> f32 {
    let edge = params.edge_fade_distance;
    let fade_x = smoothstep(0.0, edge, uv.x) * smoothstep(0.0, edge, 1.0 - uv.x);
    let fade_y = smoothstep(0.0, edge, uv.y) * smoothstep(0.0, edge, 1.0 - uv.y);
    return fade_x * fade_y;
}

// ============================================================================
// Ray Marching
// ============================================================================

/// Traces a ray through the HiZ pyramid using hierarchical traversal.
///
/// Returns vec4(hit_uv, hit_depth, confidence)
fn trace_ray(
    ray_origin: vec3<f32>,      // View-space origin
    ray_dir: vec3<f32>,         // View-space direction (normalized)
    start_uv: vec2<f32>,        // Starting screen UV
) -> vec4<f32> {
    // Project ray endpoints to screen space
    let ray_end = ray_origin + ray_dir * params.max_distance;
    let end_screen = project_to_uv(ray_end);

    // Calculate screen-space ray direction
    let start_screen = vec3<f32>(start_uv, textureSampleLevel(gbuffer_depth, gbuffer_sampler, start_uv, 0.0).r);
    let screen_dir = normalize(end_screen - start_screen);

    // Initial step size based on screen resolution
    var step_size = 1.0 / f32(params.max_steps);
    var current_pos = start_screen;
    var mip_level = 0.0;

    var hit = false;
    var hit_uv = vec2<f32>(0.0);
    var hit_depth = 0.0;

    // HiZ ray march
    for (var i = 0u; i < params.max_steps; i = i + 1u) {
        // Advance along ray
        current_pos = current_pos + screen_dir * step_size;

        // Check bounds
        if current_pos.x < 0.0 || current_pos.x > 1.0 ||
           current_pos.y < 0.0 || current_pos.y > 1.0 ||
           current_pos.z < 0.0 || current_pos.z > 1.0 {
            break;
        }

        // Sample HiZ at current mip level
        let sampled_depth = sample_hiz(current_pos.xy, mip_level);

        // Check for intersection
        let depth_diff = current_pos.z - sampled_depth;

        if depth_diff > 0.0 && depth_diff < params.thickness {
            // Potential hit - refine with binary search
            hit = true;
            hit_uv = current_pos.xy;
            hit_depth = sampled_depth;

            // Binary search refinement
            var refine_pos = current_pos - screen_dir * step_size * 0.5;
            var refine_step = step_size * 0.25;

            for (var j = 0u; j < params.refinement_steps; j = j + 1u) {
                let refine_depth = sample_hiz(refine_pos.xy, 0.0);
                let refine_diff = refine_pos.z - refine_depth;

                if refine_diff > 0.0 && refine_diff < params.thickness {
                    hit_uv = refine_pos.xy;
                    hit_depth = refine_depth;
                    refine_pos = refine_pos - screen_dir * refine_step;
                } else {
                    refine_pos = refine_pos + screen_dir * refine_step;
                }
                refine_step = refine_step * 0.5;
            }

            break;
        } else if depth_diff > params.thickness {
            // Behind geometry - step back and use finer mip
            mip_level = max(0.0, mip_level - 1.0);
            step_size = step_size * 0.5;
            current_pos = current_pos - screen_dir * step_size;
        } else {
            // In front of geometry - can use coarser mip for larger steps
            mip_level = min(f32(MAX_HIZ_MIPS - 1u), mip_level + 0.5);
            step_size = min(0.1, step_size * 1.5);
        }
    }

    // Calculate confidence
    var confidence = 0.0;
    if hit {
        // Edge fade
        confidence = calculate_edge_fade(hit_uv);

        // Distance fade
        let hit_view_pos = reconstruct_view_position(hit_uv, hit_depth);
        let hit_distance = length(hit_view_pos - ray_origin);
        let distance_fade = 1.0 - saturate(hit_distance / params.max_distance);
        confidence = confidence * distance_fade;

        // Apply intensity
        confidence = confidence * params.intensity;
    }

    return vec4<f32>(hit_uv, hit_depth, confidence);
}

// ============================================================================
// Main Compute Shader
// ============================================================================

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let output_size = textureDimensions(output_hit_uv);

    // Bounds check
    if global_id.x >= output_size.x || global_id.y >= output_size.y {
        return;
    }

    let pixel = vec2<i32>(global_id.xy);
    let uv = (vec2<f32>(global_id.xy) + 0.5) / vec2<f32>(output_size);

    // Apply jitter for temporal stability
    let jittered_uv = uv + vec2<f32>(params.jitter_x, params.jitter_y) / vec2<f32>(output_size);

    // Sample GBuffer
    let depth = textureSampleLevel(gbuffer_depth, gbuffer_sampler, jittered_uv, 0.0).r;
    let normal_raw = textureSampleLevel(gbuffer_normal, gbuffer_sampler, jittered_uv, 0.0).xyz;
    let roughness = textureSampleLevel(gbuffer_roughness, gbuffer_sampler, jittered_uv, 0.0).r;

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

    // Decode normal from GBuffer (assumed to be in view space or world space)
    let normal = normalize(normal_raw * 2.0 - 1.0);

    // Reconstruct view-space position
    let view_pos = reconstruct_view_position(jittered_uv, depth);

    // Calculate reflection direction in view space
    let view_dir = normalize(-view_pos); // Direction from surface to camera
    let reflect_dir = reflect(-view_dir, normal);

    // Skip reflections pointing away from the camera
    if reflect_dir.z > 0.0 {
        textureStore(output_hit_uv, pixel, vec4<f32>(0.0));
        textureStore(output_mask, pixel, vec4<f32>(0.0));
        return;
    }

    // Trace the reflection ray
    let result = trace_ray(view_pos, reflect_dir, jittered_uv);

    // Store results
    textureStore(output_hit_uv, pixel, vec4<f32>(result.xy, 0.0, 0.0));
    textureStore(output_mask, pixel, vec4<f32>(result.w, 0.0, 0.0, 1.0));
}
