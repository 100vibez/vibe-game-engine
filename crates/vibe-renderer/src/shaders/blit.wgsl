// Simple Blit Shader
//
// Copies an HDR texture to the output with basic exposure and gamma correction.
// Uses a full-screen triangle technique for efficiency.

// ============================================================================
// Uniform Structure
// ============================================================================

struct BlitParams {
    /// Exposure multiplier.
    exposure: f32,
    /// Gamma correction value (typically 2.2).
    gamma: f32,
    /// Whether to apply tonemapping (1 = on, 0 = off).
    apply_tonemap: u32,
    /// Padding for alignment.
    _padding0: u32,
}

// ============================================================================
// Bind Groups
// ============================================================================

@group(0) @binding(0) var src_texture: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;
@group(0) @binding(2) var<uniform> params: BlitParams;

// ============================================================================
// Vertex Shader
// ============================================================================

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

/// Full-screen triangle vertex shader.
/// Generates a triangle covering the entire screen from vertex index.
@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Generate full-screen triangle vertices
    let x = f32(i32(vertex_index) / 2) * 4.0 - 1.0;
    let y = f32(i32(vertex_index) % 2) * 4.0 - 1.0;

    out.position = vec4<f32>(x, y, 0.0, 1.0);

    // Calculate UV coordinates (Y flipped for correct sampling)
    out.uv = vec2<f32>(
        (x + 1.0) * 0.5,
        (1.0 - y) * 0.5
    );

    return out;
}

// ============================================================================
// Fragment Shader
// ============================================================================

/// Simple ACES tonemapping for HDR to LDR conversion.
fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return saturate((x * (a * x + b)) / (x * (c * x + d) + e));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample source texture
    let hdr = textureSample(src_texture, src_sampler, in.uv).rgb;

    var color = hdr;
    if params.apply_tonemap != 0u {
        // Apply exposure
        let exposed = color * params.exposure;
        color = aces_tonemap(exposed);
    }

    // Output is sRGB format, so linear values are automatically converted
    return vec4<f32>(color, 1.0);
}
