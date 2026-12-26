// FXAA 3.x Style Shader (Production-Grade)
//
// Luma-based edge detection with directional search and subpixel blending.
// Based on Timothy Lottes' FXAA algorithm (NVIDIA).
//
// This is a single-pass post-process anti-aliasing technique that works
// by detecting edges in the image (via luma contrast) and blending pixels
// along those edges to reduce aliasing artifacts.

// ============================================================================
// Uniform Structures
// ============================================================================

/// FXAA parameters passed from CPU.
struct FxaaParams {
    /// Reciprocal of screen resolution (1.0 / width, 1.0 / height).
    texel_size: vec2<f32>,
    /// Edge detection threshold. Lower values detect more edges.
    /// Default: 0.125. Range: 0.063 to 0.333.
    edge_threshold: f32,
    /// Minimum edge detection threshold for dark areas.
    /// Default: 0.0312. Range: 0.0312 to 0.0833.
    edge_threshold_min: f32,
    /// Sub-pixel aliasing removal amount.
    /// Default: 0.75. Range: 0.0 (off) to 1.0 (full).
    subpixel_quality: f32,
    /// Quality preset: 0=Low, 1=Medium, 2=High, 3=Ultra.
    /// Controls span_max: Low=6, Medium=8, High=10, Ultra=12
    quality_preset: u32,
    /// Padding for 16-byte alignment.
    _padding: vec2<f32>,
}

// ============================================================================
// Bind Groups
// ============================================================================

@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;
@group(0) @binding(2) var<uniform> params: FxaaParams;

/// How the picture goes to the display (`rounding.wgsl`).
struct ToDisplay {
    /// The steps of the target from black to white, or 0 for no noise before the rounding.
    rounding_steps: f32,
    /// The texel of the noise's tile that the first pixel has, counted row after row.
    rounding_first: f32,
    /// 1.0 if the shader must encode to sRGB, 0.0 if the target does.
    encode_srgb: f32,
    _padding: f32,
}

@group(1) @binding(0) var<uniform> to_display: ToDisplay;
/// The numbers of the noise, as tone mapping has them where it is the last pass.
@group(1) @binding(1) var rounding_tile: texture_2d<f32>;

fn rounding_numbers() -> vec3<f32> {
    return vec3(to_display.rounding_steps, to_display.rounding_first, to_display.encode_srgb);
}

// ============================================================================
// Vertex Shader
// ============================================================================

/// Vertex output for full-screen pass.
struct VertexOutput {
    /// Clip-space position.
    @builtin(position) position: vec4<f32>,
    /// Texture coordinates.
    @location(0) uv: vec2<f32>,
}

/// Vertex shader that generates a full-screen triangle from vertex ID.
@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Generate full-screen triangle vertices from vertex index
    let x = f32(i32(vertex_index) / 2) * 4.0 - 1.0;
    let y = f32(i32(vertex_index) % 2) * 4.0 - 1.0;

    out.position = vec4<f32>(x, y, 0.0, 1.0);

    // UV coordinates: map from [-1, 1] to [0, 1]
    // Y is flipped for correct texture orientation
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);

    return out;
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Calculates perceptual luminance from RGB color.
/// Uses Rec. 709 coefficients.
fn luma(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

/// Samples RGB at given UV.
fn sample_rgb(uv: vec2<f32>) -> vec3<f32> {
    return textureSample(input_texture, input_sampler, uv).rgb;
}

/// Clamps UV to valid range.
fn clamp_uv(uv: vec2<f32>) -> vec2<f32> {
    return clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
}

/// Gets span_max based on quality preset.
fn get_span_max() -> f32 {
    switch params.quality_preset {
        case 0u: { return 6.0; }  // Low
        case 1u: { return 8.0; }  // Medium
        case 2u: { return 10.0; } // High
        case 3u: { return 12.0; } // Ultra
        default: { return 8.0; }
    }
}

// ============================================================================
// FXAA Core Algorithm
// ============================================================================

/// Performs FXAA on the input pixel.
fn fxaa_resolve(uv: vec2<f32>) -> vec3<f32> {
    let px = params.texel_size;
    let span_max = get_span_max();

    // Sample center and diagonal neighbors
    let rgb_m  = sample_rgb(uv);
    let rgb_nw = sample_rgb(clamp_uv(uv + vec2<f32>(-1.0, -1.0) * px));
    let rgb_ne = sample_rgb(clamp_uv(uv + vec2<f32>( 1.0, -1.0) * px));
    let rgb_sw = sample_rgb(clamp_uv(uv + vec2<f32>(-1.0,  1.0) * px));
    let rgb_se = sample_rgb(clamp_uv(uv + vec2<f32>( 1.0,  1.0) * px));

    // Compute luma for edge detection
    let l_m  = luma(rgb_m);
    let l_nw = luma(rgb_nw);
    let l_ne = luma(rgb_ne);
    let l_sw = luma(rgb_sw);
    let l_se = luma(rgb_se);

    // Find min/max luma in neighborhood
    let l_min = min(l_m, min(min(l_nw, l_ne), min(l_sw, l_se)));
    let l_max = max(l_m, max(max(l_nw, l_ne), max(l_sw, l_se)));
    let l_range = l_max - l_min;

    // Early exit if no edge (low contrast)
    let edge_thresh = max(params.edge_threshold_min, l_max * params.edge_threshold);
    if l_range < edge_thresh {
        return rgb_m;
    }

    // Compute edge direction from luma gradients
    // This finds the perpendicular to the edge
    var dir = vec2<f32>(
        -((l_nw + l_ne) - (l_sw + l_se)),
         ((l_nw + l_sw) - (l_ne + l_se))
    );

    // Reduce direction on low-contrast edges (prevents excessive blur)
    let luma_sum = l_nw + l_ne + l_sw + l_se;
    let dir_reduce = max(luma_sum * (0.25 * 0.5) * params.subpixel_quality, 1e-6);
    let rcp_dir_min = 1.0 / (min(abs(dir.x), abs(dir.y)) + dir_reduce);

    // Normalize direction and clamp span
    dir = clamp(dir * rcp_dir_min, vec2<f32>(-span_max), vec2<f32>(span_max)) * px;

    // Sample along edge direction (FXAA 3.x style)
    // A: inner samples at 1/3 and 2/3 along direction
    let rgb_a = 0.5 * (
        sample_rgb(clamp_uv(uv + dir * (1.0 / 3.0 - 0.5))) +
        sample_rgb(clamp_uv(uv + dir * (2.0 / 3.0 - 0.5)))
    );

    // B: outer samples at 0 and 1 along direction, blended with A
    let rgb_b = rgb_a * 0.5 + 0.25 * (
        sample_rgb(clamp_uv(uv + dir * (0.0 / 3.0 - 0.5))) +
        sample_rgb(clamp_uv(uv + dir * (3.0 / 3.0 - 0.5)))
    );

    // Choose result based on luma containment
    // If B's luma is outside the local range, use A (prevents over-blurring)
    let l_b = luma(rgb_b);
    if (l_b < l_min) || (l_b > l_max) {
        return rgb_a;
    }
    return rgb_b;
}

// ============================================================================
// Fragment Shader
// ============================================================================

/// Fragment shader that applies FXAA to the input texture, which holds light, and takes the
/// picture to the display: with the film grain, and rounded once.
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let grain = grain_here(in.position);
    let rgb = fxaa_resolve(in.uv);
    return vec4<f32>(shown(rgb, grain, in.position), 1.0);
}

/// Only takes the input texture, which has the size of the target, to the display.
@fragment
fn fs_unsmoothed(in: VertexOutput) -> @location(0) vec4<f32> {
    let grain = grain_here(in.position);
    let color = textureLoad(input_texture, vec2<i32>(in.position.xy), 0).rgb;
    return vec4<f32>(shown(color, grain, in.position), 1.0);
}
