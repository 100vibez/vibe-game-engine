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
const MODE_AGX: u32 = 5u;

const MIDDLE_GREY: f32 = 0.18;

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
    /// The weight of bloom when it is mixed into the picture.
    bloom_intensity: f32,
    /// 1.0 if the shader must encode to sRGB, 0.0 if the target does.
    encode_srgb: f32,
    /// The steps of the target from black to white, or 0 for no noise before the rounding.
    rounding_steps: f32,
    /// The texel of the noise's tile that the first pixel has, counted row after row.
    rounding_first: f32,
    grade: Grade,
    /// The vignette: its strength, and the squares of the tangents of half the view.
    vignette: vec4<f32>,
}

/// The colour grading of the scene (`GradeUniform` in `grading.rs`).
struct Grade {
    /// The matrix of the white balance; the w of the first column is 1 if there is grading.
    white: array<vec4<f32>, 3>,
    /// The tint of the dark parts, and the contrast.
    shadows: vec4<f32>,
    /// The tint of the middle, and the saturation.
    midtones: vec4<f32>,
    /// The tint of the bright parts.
    highlights: vec4<f32>,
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
/// This is the approximation of Krzysztof Narkowicz.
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

// From linear light with the colours of sRGB to those of Rec. 2020, and back
const SRGB_TO_REC2020 = mat3x3<f32>(
    vec3<f32>(0.6274, 0.0691, 0.0164),
    vec3<f32>(0.3293, 0.9195, 0.0880),
    vec3<f32>(0.0433, 0.0113, 0.8956),
);
const REC2020_TO_SRGB = mat3x3<f32>(
    vec3<f32>(1.6605, -0.1246, -0.0182),
    vec3<f32>(-0.5876, 1.1329, -0.1006),
    vec3<f32>(-0.0728, -0.0083, 1.1187),
);
// Moves colours towards grey before the curve, so that strong ones become white and do not
// change their hue when they get too bright, and back
const AGX_INSET = mat3x3<f32>(
    vec3<f32>(0.856627153315983, 0.137318972929847, 0.11189821299995),
    vec3<f32>(0.0951212405381588, 0.761241990602591, 0.0767994186031903),
    vec3<f32>(0.0482516061458583, 0.101439036467562, 0.811302368396859),
);
const AGX_OUTSET = mat3x3<f32>(
    vec3<f32>(1.1271005818144368, -0.1413297634984383, -0.14132976349843826),
    vec3<f32>(-0.11060664309660323, 1.157823702216272, -0.11060664309660294),
    vec3<f32>(-0.016493938717834573, -0.016493938717834257, 1.2519364065950405),
);
// Range of light in stops. 0.18 is in the middle of 10 stops below and 6.5 above.
const AGX_DARKEST: f32 = -12.47393;
const AGX_BRIGHTEST: f32 = 4.026069;

/// AgX by Troy Sobotka, with the matrices of an open implementation and the curve of Benjamin Wrensch.
fn agx(color: vec3<f32>) -> vec3<f32> {
    let inset = AGX_INSET * (SRGB_TO_REC2020 * color);
    let stops = log2(max(inset, vec3<f32>(1e-10)));
    let x = saturate((stops - AGX_DARKEST) / (AGX_BRIGHTEST - AGX_DARKEST));
    let x2 = x * x;
    let x4 = x2 * x2;
    let curve = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x
        + 0.4298 * x2 + 0.1191 * x - 0.00232;
    let outset = max(AGX_OUTSET * curve, vec3<f32>(0.0));
    return REC2020_TO_SRGB * pow(outset, vec3<f32>(2.2));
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
        case MODE_AGX: {
            return agx(hdr);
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

/// The place in the glow of a place in the picture. The glow has half the pixels, and with an edge
/// (REQ-RND-106) it has a border around the picture, of an even number of them.
fn in_glow(uv: vec2<f32>) -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(hdr_texture));
    let wide = 2.0 * vec2<f32>(textureDimensions(bloom_texture));
    let border = 2.0 * round((wide - size) / 4.0);
    if border.x <= 0.0 {
        return uv;
    }
    return (uv * size + border) / (size + 2.0 * border);
}

/// The light of a pixel with bloom, before the exposure.
fn glowing(in: VertexOutput) -> vec3<f32> {
    // The picture has the size of the target. Its pixel is read as it is, because a filter may
    // add a little of the pixels beside it, which shows next to a hard edge.
    let scene = textureLoad(hdr_texture, vec2<i32>(in.position.xy), 0).rgb;
    let bloom = textureSample(bloom_texture, hdr_sampler, in_glow(in.uv)).rgb;
    // The glow is a part of the light that is spread around, so it adds none (ADR-0126). Under
    // temporal smoothing it also has what the smoothing took from small lamps (REQ-RND-103).
    return mix(scene, bloom, params.bloom_intensity);
}

/// Converts exposed light to displayable colours, with the `grain` of the pixel at `position`.
fn display(
    exposed: vec3<f32>,
    uv: vec2<f32>,
    grain: vec3<f32>,
    position: vec4<f32>,
) -> vec4<f32> {
    var hdr = with_vignette(max(exposed, vec3(0.0)), uv);
    if params.grade.white[0].w > 0.0 {
        hdr = graded(hdr);
    }
    let color = saturate(apply_tonemapping(hdr, params.mode, params.white_point));
    let filmed = grained(color, grain);
    if params.rounding_steps > 0.0 {
        // Rounded here, with noise before (`rounding.wgsl`). A target that encodes on write
        // gets the light of the whole step, which it encodes to that step again.
        let stored = rounded(filmed, position);
        if params.encode_srgb > 0.5 {
            return vec4<f32>(stored, 1.0);
        }
        return vec4<f32>(srgb_to_linear(stored), 1.0);
    }

    // sRGB targets encode on write, other targets need it done here.
    if params.encode_srgb > 0.5 {
        return vec4<f32>(linear_to_srgb(filmed), 1.0);
    }
    return vec4<f32>(filmed, 1.0);
}

/// Adds bloom, applies exposure and converts HDR to displayable colours.
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let grain = grain_here(in.position);
    return display(glowing(in) * params.exposure * automatic.x, in.uv, grain, in.position);
}

// ============================================================================
// Colour grading (ADR-0178)
// ============================================================================

/// The lowest channel, as a part of the brightness, below which a step holds a colour back.
const HELD_FROM: f32 = 0.03;
/// How many stops below and above middle grey the tints of the dark and the bright parts are
/// whole.
const ZONE_STOPS: f32 = 4.0;
/// The stops around middle grey in which contrast grows. Beyond them it stays as it is there.
const CONTRAST_STOPS: vec2<f32> = vec2(-16.0, 8.0);

/// The lowest channel of a colour as a part of its brightness `grey`.
fn lowest_part(color: vec3<f32>, grey: f32) -> f32 {
    return min(color.r, min(color.g, color.b)) / grey;
}

/// A colour of the brightness `grey` after a step that can take it out of the range of the
/// display, drawn towards grey so that no channel is below 0. Its brightness stays. The hold
/// begins softly at HELD_FROM, or at the lowest part `was` that the colour had before the step
/// when that was lower: a colour that the step did not change stays as it is.
fn held(color: vec3<f32>, grey: f32, was: f32) -> vec3<f32> {
    let lowest = lowest_part(color, grey);
    let edge = clamp(was, 0.0, HELD_FROM);
    if lowest >= edge {
        return color;
    }
    let to = edge * exp(lowest / max(edge, 1e-6) - 1.0);
    let part = (1.0 - to) / (1.0 - lowest);
    return max(vec3(grey) + (color - vec3(grey)) * part, vec3(0.0));
}

/// Exposed light with the white balance, the tints, the contrast and the saturation of the
/// scene, in this order.
fn graded(light: vec3<f32>) -> vec3<f32> {
    let grade = params.grade;
    let white = mat3x3(grade.white[0].xyz, grade.white[1].xyz, grade.white[2].xyz);
    let balanced = white * light;
    let before = max(luminance(balanced), 1e-6);
    let at_first = lowest_part(light, max(luminance(light), 1e-6));
    var color = held(balanced, before, at_first);

    let stops = log2(before / MIDDLE_GREY);
    let dark = 1.0 - smoothstep(-ZONE_STOPS, 0.0, stops);
    let bright = smoothstep(0.0, ZONE_STOPS, stops);
    color *= grade.shadows.rgb * dark + grade.midtones.rgb * (1.0 - dark - bright)
        + grade.highlights.rgb * bright;

    // The same factor for every channel, so that the hue stays.
    let tinted = max(luminance(color), 1e-6);
    let from_grey = clamp(log2(tinted / MIDDLE_GREY), CONTRAST_STOPS.x, CONTRAST_STOPS.y);
    color *= exp2(from_grey * (grade.shadows.w - 1.0));

    let grey = max(luminance(color), 1e-9);
    let saturated = vec3(grey) + (color - vec3(grey)) * grade.midtones.w;
    return held(saturated, grey, lowest_part(color, grey));
}

// ============================================================================
// Local exposure (ADR-0125)
// ============================================================================

/// How bright regions get an exposure of their own.
struct LocalParams {
    /// Stops above middle grey at which a region begins to be compressed.
    highlights_from: f32,
    /// The part of each stop above it that a region keeps.
    contrast: f32,
    /// The part of the base that comes from the wide blur, not from the grid.
    wide_part: f32,
    /// The part of each stop that a bright region keeps below its level.
    region_contrast: f32,
}

// The bilateral grid: a sum of stops above GRID_DARKEST and a sum of weights in each bin
@group(1) @binding(0) var local_grid: texture_3d<f32>;
// The same, summed over the bins and blurred wide (xy), and the level of the region around
// each cell, in stops above GRID_DARKEST (z)
@group(1) @binding(1) var local_wide: texture_2d<f32>;
@group(1) @binding(2) var local_sampler: sampler;
@group(1) @binding(3) var<uniform> local: LocalParams;

// As in `local_exposure.wgsl`
const GRID_DEPTH: f32 = 64.0;
const GRID_DARKEST: f32 = -14.0;
const GRID_BRIGHTEST: f32 = 14.0;
// The width in stops over which the compression begins, so that it has no edge
const KNEE: f32 = 1.0;
// How many stops below the level of a bright region keep its region contrast
const REGION_RANGE: f32 = 3.0;

/// `x` stops above the start of the compression, compressed by `contrast` with a soft knee.
fn compressed(x: f32, contrast: f32) -> f32 {
    let half = KNEE * 0.5;
    if x <= -half {
        return x;
    }
    if x >= half {
        return contrast * x;
    }
    let into = x + half;
    return x + (contrast - 1.0) * into * into / (2.0 * KNEE);
}

/// The mean stops of a sum of stops and a sum of weights, or `fallback` without weight.
fn mean_stops(sums: vec2<f32>, fallback: f32) -> f32 {
    return select(fallback, sums.x / sums.y + GRID_DARKEST, sums.y > 1e-6);
}

/// The base `x` and the level of its region `level`, both in stops above the start of the
/// compression, mapped for the display. Without a bright region this is `compressed`. In a
/// region whose level is above the start, the level is compressed as before, and the base
/// below it falls from there by `region_contrast` of each stop for REGION_RANGE stops and by
/// `contrast` further down, until it meets the light as it is: a street seen through a
/// window keeps its sun and shade, and its dark glass, while the room stays as it was. The
/// lower of the two curves is taken, so the result rises with `x` and never changes the
/// light below the start.
fn mapped(x: f32, level: f32) -> f32 {
    let y = compressed(x, local.contrast);
    if x >= level || level <= -0.5 * KNEE {
        return y;
    }
    let below = level - x;
    let within = min(below, REGION_RANGE);
    let line = compressed(level, local.contrast) - local.region_contrast * within
        - local.contrast * (below - within);
    return min(y, line);
}

/// Stops by which local exposure changes a pixel of brightness `luma`.
fn local_stops(luma: f32, uv: vec2<f32>, exposure: f32) -> f32 {
    let stops = clamp(log2(max(luma, exp2(GRID_DARKEST))), GRID_DARKEST, GRID_BRIGHTEST);
    let bin = (stops - GRID_DARKEST) / (GRID_BRIGHTEST - GRID_DARKEST) * (GRID_DEPTH - 1.0);
    let place = vec3<f32>(uv, (bin + 0.5) / GRID_DEPTH);
    let near = textureSampleLevel(local_grid, local_sampler, place, 0.0).xy;
    let wide = textureSampleLevel(local_wide, local_sampler, uv, 0.0).xyz;
    let wide_base = mean_stops(wide.xy, stops);
    // A pixel whose brightness was not counted near it takes the wide base.
    let base = mix(mean_stops(near, wide_base), wide_base, local.wide_part);
    let start = log2(exposure / MIDDLE_GREY) - local.highlights_from;
    let x = base + start;
    return mapped(x, wide.z + GRID_DARKEST + start) - x;
}

/// Stops by which local exposure changes glow of brightness `luma`: as much as light of its
/// brightness, so that the glow of a bright window or lamp keeps its part of their light.
fn glow_stops(luma: f32, exposure: f32) -> f32 {
    let x = log2(max(luma * exposure, 1e-6) / MIDDLE_GREY) - local.highlights_from;
    return compressed(x, local.contrast) - x;
}

/// As `fs_main`, with local exposure. The picture and its glow are each compressed by
/// their own brightness, so that glow made of light that local exposure darkens does not
/// stay bright over a dark frame (ADR-0125).
@fragment
fn fs_local(in: VertexOutput) -> @location(0) vec4<f32> {
    let grain = grain_here(in.position);
    let exposure = params.exposure * automatic.x;
    let scene = textureLoad(hdr_texture, vec2<i32>(in.position.xy), 0).rgb;
    let bloom = textureSample(bloom_texture, hdr_sampler, in_glow(in.uv)).rgb;
    let sharp = scene * exp2(local_stops(luminance(scene), in.uv, exposure));
    let glow = bloom * exp2(glow_stops(luminance(bloom), exposure));
    let light = mix(sharp, glow, params.bloom_intensity) * exposure;
    return display(light, in.uv, grain, in.position);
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
