// Tone Mapping Shader
//
// Converts HDR rendered images to LDR for display using various
// tone mapping operators. Uses a full-screen triangle technique.

// ============================================================================
// Constants
// ============================================================================

// Tone mapping mode constants (must match ToneMappingMode enum)
const MODE_REINHARD: u32 = 0u;
const MODE_REINHARD_EXTENDED: u32 = 1u;
const MODE_ACES: u32 = 2u;
const MODE_UNCHARTED2: u32 = 3u;
const MODE_LINEAR: u32 = 4u;

// ============================================================================
// Uniform Structures
// ============================================================================

/// Tone mapping parameters.
struct ToneMappingUniform {
    /// Tone mapping mode index (0-4).
    mode: u32,
    /// Exposure multiplier applied before tone mapping.
    exposure: f32,
    /// Gamma correction value (typically 2.2).
    gamma: f32,
    /// White point for extended Reinhard operator.
    white_point: f32,
    /// Bloom intensity multiplier.
    bloom_intensity: f32,
    /// 1.0 if the shader must encode to sRGB, 0.0 if the target does.
    encode_srgb: f32,
    _padding1: f32,
    _padding2: f32,
}

// ============================================================================
// Bind Groups
// ============================================================================

@group(0) @binding(0) var hdr_texture: texture_2d<f32>;
@group(0) @binding(1) var hdr_sampler: sampler;
@group(0) @binding(2) var<uniform> params: ToneMappingUniform;
@group(0) @binding(3) var bloom_texture: texture_2d<f32>;
// Factor for the light from the automatic exposure (x)
@group(0) @binding(4) var<uniform> automatic: vec4<f32>;

// ============================================================================
// Vertex Shader
// ============================================================================

/// Vertex output for the full-screen pass.
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

/// Full-screen triangle vertex shader.
///
/// Generates a triangle covering the entire screen from vertex index.
/// This is more efficient than a full-screen quad as it requires only
/// 3 vertices instead of 4 (or 6 with indexed drawing).
///
/// Vertex positions in clip space:
/// - Vertex 0: (-1, -1) -> UV (0, 1)
/// - Vertex 1: ( 3, -1) -> UV (2, 1)
/// - Vertex 2: (-1,  3) -> UV (0, -1)
@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Generate full-screen triangle
    // The triangle extends beyond the screen to ensure full coverage
    let x = f32(i32(vertex_index) / 2) * 4.0 - 1.0;
    let y = f32(i32(vertex_index) % 2) * 4.0 - 1.0;

    out.position = vec4<f32>(x, y, 0.0, 1.0);

    // Calculate UV coordinates
    // Convert from clip space [-1, 1] to UV space [0, 1]
    // Note: Y is flipped for correct texture sampling
    out.uv = vec2<f32>(
        (x + 1.0) * 0.5,
        (1.0 - y) * 0.5
    );

    return out;
}

// ============================================================================
// Tone Mapping Operators
// ============================================================================

/// Simple Reinhard tone mapping operator.
///
/// Formula: color / (1 + color)
///
/// Produces a soft, somewhat muted look. Simple and efficient but
/// can lose detail in bright highlights.
fn reinhard(color: vec3<f32>) -> vec3<f32> {
    return color / (vec3(1.0) + color);
}

/// Extended Reinhard with white point control.
///
/// Formula: color * (1 + color / white^2) / (1 + color)
///
/// Allows specifying a white point to preserve more highlight detail.
/// Values above the white point will still be slightly compressed.
fn reinhard_extended(color: vec3<f32>, white: f32) -> vec3<f32> {
    let white_sq = white * white;
    let numerator = color * (vec3(1.0) + color / white_sq);
    let denominator = vec3(1.0) + color;
    return numerator / denominator;
}

/// ACES filmic tone mapping approximation.
///
/// Industry-standard curve used in film and games. Provides excellent
/// color preservation and a pleasing S-curve response.
///
/// This is the Stephen Hill approximation of the RRT+ODT fit.
fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return saturate((x * (a * x + b)) / (x * (c * x + d) + e));
}

/// Uncharted 2 filmic tone mapping operator.
///
/// The operator developed for Uncharted 2 by John Hable.
/// Provides a filmic look with good highlight compression.
fn uncharted2_partial(x: vec3<f32>) -> vec3<f32> {
    let A = 0.15; // Shoulder strength
    let B = 0.50; // Linear strength
    let C = 0.10; // Linear angle
    let D = 0.20; // Toe strength
    let E = 0.02; // Toe numerator
    let F = 0.30; // Toe denominator

    return ((x * (A * x + C * B) + D * E) / (x * (A * x + B) + D * F)) - E / F;
}

/// Full Uncharted 2 tone mapping with white point normalization.
fn uncharted2(color: vec3<f32>) -> vec3<f32> {
    let exposure_bias = 2.0;
    let curr = uncharted2_partial(color * exposure_bias);

    let W = vec3<f32>(11.2); // Linear white point
    let white_scale = vec3(1.0) / uncharted2_partial(W);

    return curr * white_scale;
}

/// Linear passthrough (clamp only).
///
/// No tone mapping applied, just clamps values to [0, 1].
/// Useful for debugging HDR rendering.
fn linear(color: vec3<f32>) -> vec3<f32> {
    return saturate(color);
}

// ============================================================================
// Main Tone Mapping Function
// ============================================================================

/// Applies the selected tone mapping operator.
fn apply_tonemapping(hdr: vec3<f32>, mode: u32, white_point: f32) -> vec3<f32> {
    switch mode {
        case MODE_REINHARD: {
            return reinhard(hdr);
        }
        case MODE_REINHARD_EXTENDED: {
            return reinhard_extended(hdr, white_point);
        }
        case MODE_ACES: {
            return aces_filmic(hdr);
        }
        case MODE_UNCHARTED2: {
            return uncharted2(hdr);
        }
        case MODE_LINEAR: {
            return linear(hdr);
        }
        default: {
            // Default to ACES
            return aces_filmic(hdr);
        }
    }
}

// ============================================================================
// Fragment Shader
// ============================================================================

/// Adds bloom, applies exposure and converts HDR to displayable colours.
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let scene = textureSample(hdr_texture, hdr_sampler, in.uv).rgb;
    let bloom = textureSample(bloom_texture, hdr_sampler, in.uv).rgb;
    let hdr = max((scene + bloom * params.bloom_intensity) * params.exposure * automatic.x, vec3(0.0));
    let color = saturate(apply_tonemapping(hdr, params.mode, params.white_point));

    // sRGB targets encode on write, other targets need it done here.
    if params.encode_srgb > 0.5 {
        return vec4<f32>(linear_to_srgb(color), 1.0);
    }
    return vec4<f32>(color, 1.0);
}

// ============================================================================
// Utility Functions (for use by other shaders)
// ============================================================================

/// Converts linear color to sRGB.
/// Can be used when gamma is already handled by the output format.
fn linear_to_srgb(linear: vec3<f32>) -> vec3<f32> {
    let cutoff = linear < vec3(0.0031308);
    let higher = vec3(1.055) * pow(linear, vec3(1.0 / 2.4)) - vec3(0.055);
    let lower = linear * vec3(12.92);
    return select(higher, lower, cutoff);
}

/// Converts sRGB color to linear.
fn srgb_to_linear(srgb: vec3<f32>) -> vec3<f32> {
    let cutoff = srgb < vec3(0.04045);
    let higher = pow((srgb + vec3(0.055)) / vec3(1.055), vec3(2.4));
    let lower = srgb / vec3(12.92);
    return select(higher, lower, cutoff);
}

/// Calculates luminance of a color (Rec. 709 coefficients).
fn luminance(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
}
