// Screen-Space Reflections - Resolve Pass Shader
//
// Blends SSR hit results with IBL fallback for a complete reflection.
// Uses roughness-based blur and confidence-based blending.

// ============================================================================
// Uniform Structures
// ============================================================================

struct ResolveParams {
    screen_size: vec2<f32>,
    inv_screen_size: vec2<f32>,
    max_roughness_mip: f32,
    ssr_enabled: u32,
    debug_mode: u32,
    _padding: u32,
}

// ============================================================================
// Bindings
// ============================================================================

@group(0) @binding(0) var<uniform> params: ResolveParams;

// SSR results
@group(1) @binding(0) var ssr_hit_uv: texture_2d<f32>;
@group(1) @binding(1) var ssr_mask: texture_2d<f32>;
@group(1) @binding(2) var ssr_sampler: sampler;

// Scene color for reflection sampling
@group(2) @binding(0) var scene_color: texture_2d<f32>;
@group(2) @binding(1) var scene_sampler: sampler;

// GBuffer for roughness and normal
@group(3) @binding(0) var gbuffer_roughness: texture_2d<f32>;
@group(3) @binding(1) var gbuffer_normal: texture_2d<f32>;
@group(3) @binding(2) var gbuffer_sampler: sampler;

// IBL fallback
@group(4) @binding(0) var ibl_prefilter: texture_cube<f32>;
@group(4) @binding(1) var ibl_sampler: sampler;

// ============================================================================
// Vertex Shader (Full-screen quad)
// ============================================================================

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Full-screen triangle
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);

    out.position = vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, 1.0 - y);

    return out;
}

// ============================================================================
// Fragment Shader
// ============================================================================

/// Samples scene color with roughness-based blur.
fn sample_reflection(hit_uv: vec2<f32>, roughness: f32) -> vec3<f32> {
    // For rough surfaces, use a small blur kernel
    if roughness < 0.1 {
        return textureSample(scene_color, scene_sampler, hit_uv).rgb;
    }

    // Simple 3x3 blur weighted by roughness
    let blur_radius = roughness * 2.0 * params.inv_screen_size;
    var color = vec3<f32>(0.0);
    var weight = 0.0;

    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * blur_radius;
            let sample_uv = hit_uv + offset;

            // Skip out-of-bounds samples
            if sample_uv.x >= 0.0 && sample_uv.x <= 1.0 &&
               sample_uv.y >= 0.0 && sample_uv.y <= 1.0 {
                let w = 1.0 / (1.0 + f32(abs(x) + abs(y)));
                color = color + textureSample(scene_color, scene_sampler, sample_uv).rgb * w;
                weight = weight + w;
            }
        }
    }

    return color / max(weight, 0.001);
}

/// Samples IBL fallback based on reflection direction and roughness.
fn sample_ibl_fallback(normal: vec3<f32>, view_dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    let reflect_dir = reflect(-view_dir, normal);
    let mip = roughness * params.max_roughness_mip;
    return textureSampleLevel(ibl_prefilter, ibl_sampler, reflect_dir, mip).rgb;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;

    // Base scene color
    let scene_color_sample = textureSample(scene_color, scene_sampler, uv).rgb;

    // Sample SSR results
    let hit_data = textureSample(ssr_hit_uv, ssr_sampler, uv);
    let hit_uv = hit_data.xy;
    let hit_depth = hit_data.z;
    let ssr_confidence = textureSample(ssr_mask, ssr_sampler, uv).r;

    // Sample GBuffer
    let roughness = textureSample(gbuffer_roughness, gbuffer_sampler, uv).r;
    let normal = normalize(textureSample(gbuffer_normal, gbuffer_sampler, uv).xyz);

    if params.debug_mode == 1u {
        return vec4<f32>(vec3<f32>(ssr_confidence), 1.0);
    }
    if params.debug_mode == 2u {
        return vec4<f32>(hit_uv, 0.0, 1.0);
    }
    if params.debug_mode == 3u {
        return vec4<f32>(vec3<f32>(hit_depth), 1.0);
    }

    // Early out if SSR is disabled
    if params.ssr_enabled == 0u {
        return vec4<f32>(scene_color_sample, 1.0);
    }

    // Sample SSR reflection
    var ssr_color = vec3<f32>(0.0);
    if ssr_confidence > 0.001 {
        ssr_color = sample_reflection(hit_uv, roughness);
    }

    // Sample IBL fallback
    // View direction pointing away from the camera (approximation using normal)
    let view_dir = vec3<f32>(0.0, 0.0, -1.0); // Simplified for now
    let ibl_color = sample_ibl_fallback(normal, view_dir, roughness);

    // Blend SSR with IBL based on confidence
    // High confidence = more SSR, low confidence = more IBL
    let final_reflection = mix(ibl_color, ssr_color, ssr_confidence);

    // Blend reflections onto the existing scene color using roughness as a weight.
    let reflect_weight = clamp((1.0 - roughness) * ssr_confidence, 0.0, 1.0);
    let final_color = mix(scene_color_sample, final_reflection, reflect_weight);

    return vec4<f32>(final_color, 1.0);
}
