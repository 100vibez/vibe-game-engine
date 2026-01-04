// =============================================================================
// SSR Composite Shader
// =============================================================================
// Blends screen-space reflections into the HDR scene.
//
// Pipeline position: After SSR compute, before TAA
// Input: HDR scene (rgb + reflection mask in alpha), SSR texture (half-res)
// Output: HDR scene with SSR blended in
//
// The reflection mask (from forward pass alpha) determines how much SSR to apply:
// - Smooth surfaces (low roughness) = high mask = more SSR
// - Rough surfaces = low mask = keep original IBL

// =============================================================================
// Uniforms
// =============================================================================

struct CompositeParams {
    // Screen dimensions
    screen_size: vec2<f32>,
    inv_screen_size: vec2<f32>,
    // SSR dimensions (half-res)
    ssr_size: vec2<f32>,
    inv_ssr_size: vec2<f32>,
    // Blend parameters
    intensity: f32,          // Global SSR intensity multiplier
    max_roughness: f32,      // Maximum roughness for SSR (mask threshold)
    _pad0: f32,
    _pad1: f32,
}

// =============================================================================
// Bind Groups
// =============================================================================

@group(0) @binding(0) var hdr_texture: texture_2d<f32>;      // HDR scene (rgb + reflection mask)
@group(0) @binding(1) var ssr_texture: texture_2d<f32>;      // SSR (rgb + confidence)
@group(0) @binding(2) var linear_sampler: sampler;           // Bilinear for SSR upsampling
@group(0) @binding(3) var<uniform> params: CompositeParams;

// =============================================================================
// Vertex Shader (Fullscreen Triangle)
// =============================================================================

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// Fullscreen triangle: generates a triangle that covers the entire screen
// Uses vertex ID to generate positions without a vertex buffer
@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Generate fullscreen triangle vertices
    // vertex 0: (-1, -1), vertex 1: (3, -1), vertex 2: (-1, 3)
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);

    out.position = vec4<f32>(x, y, 0.0, 1.0);

    // UV coordinates: map from [-1,1] to [0,1]
    // Note: flip Y for texture coordinates
    out.uv = vec2<f32>(
        (x + 1.0) * 0.5,
        1.0 - (y + 1.0) * 0.5
    );

    return out;
}

// =============================================================================
// Fragment Shader
// =============================================================================

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;

    // Sample HDR scene
    // RGB = scene color, A = reflection mask (1 = reflective, 0 = matte)
    let hdr = textureSample(hdr_texture, linear_sampler, uv);
    let scene_color = hdr.rgb;
    let reflection_mask = hdr.a;

    // Early out if surface is not reflective
    if (reflection_mask <= 0.01) {
        return vec4<f32>(scene_color, 1.0);
    }

    // Sample SSR texture with bilinear filtering (upscaling from half-res)
    // RGB = reflected color, A = confidence (0 = miss, 1 = hit)
    let ssr = textureSample(ssr_texture, linear_sampler, uv);
    let ssr_color = ssr.rgb;
    let ssr_confidence = ssr.a;

    // Early out if SSR missed
    if (ssr_confidence <= 0.01) {
        return vec4<f32>(scene_color, 1.0);
    }

    // Calculate final blend weight
    // Combines SSR confidence with reflection mask and global intensity
    let blend_weight = ssr_confidence * reflection_mask * params.intensity;

    // Blend SSR with scene
    // SSR replaces the IBL specular contribution for smooth surfaces
    // The forward pass already has IBL, so we're adding the delta from SSR
    // For correct energy conservation: final = scene + ssr * weight - ibl * weight
    // But since we don't have separate IBL, we approximate with:
    // final = lerp(scene, scene + ssr, weight) which slightly over-brightens
    // A better approach would be: final = lerp(scene, ssr, weight)
    // which replaces the specular entirely
    let final_color = mix(scene_color, ssr_color, blend_weight);

    return vec4<f32>(final_color, 1.0);
}
