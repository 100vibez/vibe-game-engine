// FXAA 3.11 (Fast Approximate Anti-Aliasing) Shader
//
// Implementation based on Timothy Lottes' FXAA 3.11 algorithm (NVIDIA).
// This is a single-pass, post-process anti-aliasing technique that works
// by detecting edges in the image (via luma contrast) and blending pixels
// along those edges to reduce aliasing artifacts.
//
// Algorithm Overview:
// 1. Calculate luma for center and 4 neighbors
// 2. Compute contrast range
// 3. If low contrast, output original (no aliasing visible)
// 4. Determine if edge is horizontal or vertical
// 5. Search along edge to find endpoints
// 6. Calculate blend factor based on edge shape
// 7. Blend perpendicular to edge direction

// ============================================================================
// Constants
// ============================================================================

// Quality preset search iteration counts
const QUALITY_LOW_ITERATIONS: u32 = 3u;
const QUALITY_MEDIUM_ITERATIONS: u32 = 5u;
const QUALITY_HIGH_ITERATIONS: u32 = 8u;
const QUALITY_ULTRA_ITERATIONS: u32 = 12u;

// Search step multipliers for quality presets
// Lower quality = larger steps = fewer samples but may miss edge endpoints
const STEP_MULTIPLIER_LOW: f32 = 1.5;
const STEP_MULTIPLIER_MEDIUM: f32 = 1.0;
const STEP_MULTIPLIER_HIGH: f32 = 0.75;
const STEP_MULTIPLIER_ULTRA: f32 = 0.5;

// ============================================================================
// Uniform Structures
// ============================================================================

/// FXAA parameters passed from CPU.
struct FxaaParams {
    /// Reciprocal of screen resolution (1.0 / width, 1.0 / height).
    texel_size: vec2<f32>,
    /// Edge detection threshold. Lower values detect more edges.
    /// Default: 0.166 (1/6). Range: 0.063 to 0.333.
    edge_threshold: f32,
    /// Minimum edge detection threshold for dark areas.
    /// Default: 0.0833 (1/12). Range: 0.0312 to 0.0833.
    edge_threshold_min: f32,
    /// Sub-pixel aliasing removal amount.
    /// Default: 0.75. Range: 0.0 (off) to 1.0 (full).
    subpixel_quality: f32,
    /// Quality preset: 0=Low, 1=Medium, 2=High, 3=Ultra.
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
/// Uses the same trick as the skybox shader.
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
/// Uses standard Rec. 709 coefficients for sRGB.
fn luma(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.299, 0.587, 0.114));
}

/// Samples the input texture and returns color with luma in alpha channel.
fn sample_with_luma(uv: vec2<f32>) -> vec4<f32> {
    let color = textureSample(input_texture, input_sampler, uv);
    return vec4<f32>(color.rgb, luma(color.rgb));
}

/// Samples only the luma value at the given offset.
fn sample_luma_offset(uv: vec2<f32>, offset: vec2<f32>) -> f32 {
    let color = textureSample(input_texture, input_sampler, uv + offset * params.texel_size);
    return luma(color.rgb);
}

/// Gets the search step multiplier for the current quality preset.
fn get_step_multiplier() -> f32 {
    switch params.quality_preset {
        case 0u: { return STEP_MULTIPLIER_LOW; }
        case 1u: { return STEP_MULTIPLIER_MEDIUM; }
        case 2u: { return STEP_MULTIPLIER_HIGH; }
        case 3u: { return STEP_MULTIPLIER_ULTRA; }
        default: { return STEP_MULTIPLIER_MEDIUM; }
    }
}

/// Gets the maximum search iterations for the current quality preset.
fn get_max_iterations() -> u32 {
    switch params.quality_preset {
        case 0u: { return QUALITY_LOW_ITERATIONS; }
        case 1u: { return QUALITY_MEDIUM_ITERATIONS; }
        case 2u: { return QUALITY_HIGH_ITERATIONS; }
        case 3u: { return QUALITY_ULTRA_ITERATIONS; }
        default: { return QUALITY_MEDIUM_ITERATIONS; }
    }
}

// ============================================================================
// FXAA Core Algorithm
// ============================================================================

/// Performs FXAA on the input pixel.
fn fxaa(uv: vec2<f32>) -> vec4<f32> {
    // ========================================================================
    // Step 1: Sample center pixel and 4-connected neighbors
    // ========================================================================

    // Center pixel
    let colorM = textureSample(input_texture, input_sampler, uv);
    let lumaM = luma(colorM.rgb);

    // Cardinal neighbors
    let lumaN = sample_luma_offset(uv, vec2<f32>(0.0, -1.0));
    let lumaS = sample_luma_offset(uv, vec2<f32>(0.0, 1.0));
    let lumaE = sample_luma_offset(uv, vec2<f32>(1.0, 0.0));
    let lumaW = sample_luma_offset(uv, vec2<f32>(-1.0, 0.0));

    // ========================================================================
    // Step 2: Compute local contrast (luma range)
    // ========================================================================

    let lumaMin = min(lumaM, min(min(lumaN, lumaS), min(lumaE, lumaW)));
    let lumaMax = max(lumaM, max(max(lumaN, lumaS), max(lumaE, lumaW)));
    let lumaRange = lumaMax - lumaMin;

    // ========================================================================
    // Step 3: Early exit for low contrast areas (no visible aliasing)
    // ========================================================================

    let threshold = max(params.edge_threshold_min, lumaMax * params.edge_threshold);
    if lumaRange < threshold {
        return colorM;
    }

    // ========================================================================
    // Step 4: Sample diagonal neighbors for edge detection
    // ========================================================================

    let lumaNW = sample_luma_offset(uv, vec2<f32>(-1.0, -1.0));
    let lumaNE = sample_luma_offset(uv, vec2<f32>(1.0, -1.0));
    let lumaSW = sample_luma_offset(uv, vec2<f32>(-1.0, 1.0));
    let lumaSE = sample_luma_offset(uv, vec2<f32>(1.0, 1.0));

    // ========================================================================
    // Step 5: Compute edge direction (horizontal vs vertical)
    // ========================================================================

    let lumaNS = lumaN + lumaS;
    let lumaWE = lumaW + lumaE;

    let lumaNWSW = lumaNW + lumaSW;
    let lumaNENE = lumaNE + lumaNE;
    let lumaNWSE = lumaNW + lumaSE;
    let lumaNESW = lumaNE + lumaSW;

    // Compute horizontal and vertical edge strength
    let edgeHorz = abs(lumaNWSW - 2.0 * lumaW) +
                   abs(lumaNS - 2.0 * lumaM) * 2.0 +
                   abs(lumaNENE - 2.0 * lumaE);
    let edgeVert = abs(lumaNWSE - 2.0 * lumaN) * 0.5 +
                   abs(lumaWE - 2.0 * lumaM) * 2.0 +
                   abs(lumaNESW - 2.0 * lumaS) * 0.5;

    let isHorizontal = edgeHorz >= edgeVert;

    // ========================================================================
    // Step 6: Select edge endpoints for searching
    // ========================================================================

    // Choose the two luma values perpendicular to the edge
    let luma1 = select(lumaW, lumaN, isHorizontal);
    let luma2 = select(lumaE, lumaS, isHorizontal);

    // Compute gradients in each direction
    let gradient1 = luma1 - lumaM;
    let gradient2 = luma2 - lumaM;

    // Determine which direction has the steepest gradient
    let is1Steepest = abs(gradient1) >= abs(gradient2);

    // Normalized gradient in the steepest direction
    let gradientScaled = 0.25 * max(abs(gradient1), abs(gradient2));

    // Step length perpendicular to edge
    var stepLength = select(params.texel_size.x, params.texel_size.y, isHorizontal);
    var lumaLocalAverage = 0.0;

    if is1Steepest {
        stepLength = -stepLength;
        lumaLocalAverage = 0.5 * (luma1 + lumaM);
    } else {
        lumaLocalAverage = 0.5 * (luma2 + lumaM);
    }

    // Start position for edge search (shifted by half step perpendicular to edge)
    var currentUv = uv;
    if isHorizontal {
        currentUv.y = currentUv.y + stepLength * 0.5;
    } else {
        currentUv.x = currentUv.x + stepLength * 0.5;
    }

    // ========================================================================
    // Step 7: Edge endpoint search (iterative)
    // ========================================================================

    // Search direction along the edge
    let searchOffset = select(
        vec2<f32>(params.texel_size.x, 0.0),
        vec2<f32>(0.0, params.texel_size.y),
        isHorizontal
    );

    var uvP = currentUv + searchOffset;
    var uvN = currentUv - searchOffset;

    var lumaEndP = sample_luma_offset(uvP, vec2<f32>(0.0)) - lumaLocalAverage;
    var lumaEndN = sample_luma_offset(uvN, vec2<f32>(0.0)) - lumaLocalAverage;

    var reachedP = abs(lumaEndP) >= gradientScaled;
    var reachedN = abs(lumaEndN) >= gradientScaled;
    var reachedBoth = reachedP && reachedN;

    let stepMultiplier = get_step_multiplier();
    let maxIterations = get_max_iterations();
    var iteration = 1u;

    // Search for edge endpoints
    loop {
        if reachedBoth || iteration >= maxIterations {
            break;
        }

        if !reachedP {
            uvP = uvP + searchOffset * stepMultiplier;
            lumaEndP = luma(textureSample(input_texture, input_sampler, uvP).rgb) - lumaLocalAverage;
            reachedP = abs(lumaEndP) >= gradientScaled;
        }
        if !reachedN {
            uvN = uvN - searchOffset * stepMultiplier;
            lumaEndN = luma(textureSample(input_texture, input_sampler, uvN).rgb) - lumaLocalAverage;
            reachedN = abs(lumaEndN) >= gradientScaled;
        }
        reachedBoth = reachedP && reachedN;

        iteration = iteration + 1u;
    }

    // ========================================================================
    // Step 8: Compute final blend factor
    // ========================================================================

    // Calculate distances to edge endpoints
    var distanceP: f32;
    var distanceN: f32;
    if isHorizontal {
        distanceP = uvP.x - uv.x;
        distanceN = uv.x - uvN.x;
    } else {
        distanceP = uvP.y - uv.y;
        distanceN = uv.y - uvN.y;
    }

    // Determine which endpoint is closer
    let isDirectionN = distanceN < distanceP;
    let distanceFinal = min(distanceN, distanceP);
    let edgeLength = distanceN + distanceP;

    // Compute blend factor based on distance to edge
    let pixelOffset = -distanceFinal / edgeLength + 0.5;

    // Check if the luma at center is on the correct side of the edge
    let isLumaMSmaller = lumaM < lumaLocalAverage;
    let correctVariation = select(lumaEndN < 0.0, lumaEndP < 0.0, isDirectionN) != isLumaMSmaller;

    // Only blend if we're on the correct side
    var finalOffset = select(0.0, pixelOffset, correctVariation);

    // ========================================================================
    // Step 9: Sub-pixel anti-aliasing (blurring)
    // ========================================================================

    // Compute sub-pixel offset for additional smoothing
    let lumaAverage = (2.0 * (lumaN + lumaS + lumaE + lumaW) +
                       lumaNW + lumaNE + lumaSW + lumaSE) / 12.0;
    let subpixelOffset1 = clamp(abs(lumaAverage - lumaM) / lumaRange, 0.0, 1.0);
    let subpixelOffset2 = (-2.0 * subpixelOffset1 + 3.0) * subpixelOffset1 * subpixelOffset1;
    let subpixelOffset = subpixelOffset2 * subpixelOffset2 * params.subpixel_quality;

    // Use the larger of edge or subpixel offset
    finalOffset = max(finalOffset, subpixelOffset);

    // ========================================================================
    // Step 10: Sample with computed offset
    // ========================================================================

    var finalUv = uv;
    if isHorizontal {
        finalUv.y = finalUv.y + finalOffset * stepLength;
    } else {
        finalUv.x = finalUv.x + finalOffset * stepLength;
    }

    return textureSample(input_texture, input_sampler, finalUv);
}

// ============================================================================
// Fragment Shader
// ============================================================================

/// Fragment shader that applies FXAA to the input texture.
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return fxaa(in.uv);
}
