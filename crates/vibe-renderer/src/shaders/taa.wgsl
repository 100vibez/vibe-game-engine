// Temporal Anti-Aliasing (TAA) Resolve Shader
//
// Implementation based on industry best practices:
// - Variance clipping for anti-ghosting (better than simple min/max)
// - YCoCg color space for perceptually accurate clamping
// - Luminance-weighted blending to reduce flickering
//
// References:
// - Brian Karis, "High Quality Temporal Supersampling" (2014)
// - Alex Tardif, "Temporal Antialiasing Starter Pack"
// - Intel GameTechDev TAA implementation

// ============================================================================
// Uniforms and Bindings
// ============================================================================

struct TaaParams {
    // Reciprocal of screen resolution (1.0 / width, 1.0 / height)
    texel_size: vec2<f32>,
    // History weight for temporal blending (typically 0.9-0.95)
    feedback_factor: f32,
    // Variance clip gamma (1.0-1.5, higher = more permissive)
    variance_gamma: f32,
}

@group(0) @binding(0) var current_frame: texture_2d<f32>;
@group(0) @binding(1) var history_frame: texture_2d<f32>;
@group(0) @binding(2) var motion_vectors: texture_2d<f32>;
@group(0) @binding(3) var tex_sampler: sampler;
@group(0) @binding(4) var<uniform> params: TaaParams;

// ============================================================================
// Color Space Conversions
// ============================================================================

// RGB to YCoCg conversion
// YCoCg provides better perceptual clamping than RGB
fn rgb_to_ycocg(rgb: vec3<f32>) -> vec3<f32> {
    let y  = 0.25 * rgb.r + 0.5 * rgb.g + 0.25 * rgb.b;
    let co = 0.5 * rgb.r - 0.5 * rgb.b;
    let cg = -0.25 * rgb.r + 0.5 * rgb.g - 0.25 * rgb.b;
    return vec3<f32>(y, co, cg);
}

// YCoCg to RGB conversion
fn ycocg_to_rgb(ycocg: vec3<f32>) -> vec3<f32> {
    let y = ycocg.x;
    let co = ycocg.y;
    let cg = ycocg.z;
    let r = y + co - cg;
    let g = y + cg;
    let b = y - co - cg;
    return vec3<f32>(r, g, b);
}

// ============================================================================
// Helper Functions
// ============================================================================

// Calculate luminance for weighting
fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Tonemap to reduce influence of bright pixels in clamping
fn tonemap(c: vec3<f32>) -> vec3<f32> {
    return c / (1.0 + luminance(c));
}

// Inverse tonemap
fn inverse_tonemap(c: vec3<f32>) -> vec3<f32> {
    return c / max(1.0 - luminance(c), 0.001);
}

// ============================================================================
// Vertex Shader (Full-screen triangle)
// ============================================================================

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Generate full-screen triangle
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);

    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(
        (x + 1.0) * 0.5,
        (1.0 - y) * 0.5  // Flip Y for texture coordinates
    );

    return out;
}

// ============================================================================
// Variance Clipping
// ============================================================================

// Variance-based neighborhood clipping in YCoCg space
// This is the key to quality TAA - allows more history to survive
// while still preventing ghosting
fn variance_clip_ycocg(history_ycocg: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    // Accumulate moments for variance calculation
    var m1 = vec3<f32>(0.0);  // First moment (mean)
    var m2 = vec3<f32>(0.0);  // Second moment (for variance)
    var min_c = vec3<f32>(1e10);
    var max_c = vec3<f32>(-1e10);

    // Sample 3x3 neighborhood
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2<f32>(f32(x), f32(y)) * params.texel_size;
            let sample_rgb = textureSample(current_frame, tex_sampler, uv + offset).rgb;
            let sample_ycocg = rgb_to_ycocg(tonemap(sample_rgb));

            m1 += sample_ycocg;
            m2 += sample_ycocg * sample_ycocg;
            min_c = min(min_c, sample_ycocg);
            max_c = max(max_c, sample_ycocg);
        }
    }

    // Calculate mean and standard deviation
    let mean = m1 / 9.0;
    let variance = sqrt(abs(m2 / 9.0 - mean * mean));

    // Build AABB from variance (more permissive than simple min/max)
    // gamma controls how permissive: higher = more history preserved
    let aabb_min = mean - params.variance_gamma * variance;
    let aabb_max = mean + params.variance_gamma * variance;

    // Also clamp to absolute min/max as safety bound
    let final_min = max(aabb_min, min_c);
    let final_max = min(aabb_max, max_c);

    // Clamp history to the computed bounds
    return clamp(history_ycocg, final_min, final_max);
}

// Simple min/max clamping (fallback, lower quality)
fn minmax_clip_ycocg(history_ycocg: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    var min_c = vec3<f32>(1e10);
    var max_c = vec3<f32>(-1e10);

    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2<f32>(f32(x), f32(y)) * params.texel_size;
            let sample_rgb = textureSample(current_frame, tex_sampler, uv + offset).rgb;
            let sample_ycocg = rgb_to_ycocg(tonemap(sample_rgb));
            min_c = min(min_c, sample_ycocg);
            max_c = max(max_c, sample_ycocg);
        }
    }

    return clamp(history_ycocg, min_c, max_c);
}

// ============================================================================
// Blending
// ============================================================================

// Luminance-weighted blending to reduce flickering on bright pixels
fn taa_blend(current: vec3<f32>, history: vec3<f32>) -> vec3<f32> {
    let blend_factor = 1.0 - params.feedback_factor;  // e.g., 0.05 for 95% history

    // Weight by inverse luminance to reduce bright pixel flickering
    let lum_current = luminance(current);
    let lum_history = luminance(history);

    let weight_current = blend_factor / (1.0 + lum_current);
    let weight_history = params.feedback_factor / (1.0 + lum_history);

    let total_weight = weight_current + weight_history;
    return (current * weight_current + history * weight_history) / max(total_weight, 0.0001);
}

// Simple linear blend (faster, slightly more flickering)
fn taa_blend_simple(current: vec3<f32>, history: vec3<f32>) -> vec3<f32> {
    return mix(current, history, params.feedback_factor);
}

// ============================================================================
// Main Fragment Shader
// ============================================================================

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    // Sample motion vector (zero for static scenes without MV generation)
    let motion = textureSample(motion_vectors, tex_sampler, uv).rg;

    // Calculate history UV with motion compensation
    let history_uv = uv - motion;

    // Check bounds
    let in_bounds = all(history_uv >= vec2<f32>(0.0)) && all(history_uv <= vec2<f32>(1.0));

    // Sample current frame
    let current_rgb = textureSample(current_frame, tex_sampler, uv).rgb;

    // Sample history
    var history_rgb = textureSample(history_frame, tex_sampler, history_uv).rgb;

    // Convert to YCoCg for clamping (better perceptual results)
    let current_ycocg = rgb_to_ycocg(tonemap(current_rgb));
    var history_ycocg = rgb_to_ycocg(tonemap(history_rgb));

    // Apply variance clipping to prevent ghosting
    history_ycocg = variance_clip_ycocg(history_ycocg, uv);

    // Convert back to RGB
    history_rgb = inverse_tonemap(ycocg_to_rgb(history_ycocg));

    // Ensure non-negative (can happen due to precision)
    history_rgb = max(history_rgb, vec3<f32>(0.0));

    // Blend with luminance weighting
    var result = taa_blend(current_rgb, history_rgb);

    // If history is out of bounds, use current frame only
    if !in_bounds {
        result = current_rgb;
    }

    return vec4<f32>(result, 1.0);
}

// ============================================================================
// Alternative Entry Points
// ============================================================================

// Fast mode - simpler clamping, no luminance weighting
@fragment
fn fs_main_fast(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let motion = textureSample(motion_vectors, tex_sampler, uv).rg;
    let history_uv = uv - motion;
    let in_bounds = all(history_uv >= vec2<f32>(0.0)) && all(history_uv <= vec2<f32>(1.0));

    let current_rgb = textureSample(current_frame, tex_sampler, uv).rgb;
    var history_rgb = textureSample(history_frame, tex_sampler, history_uv).rgb;

    // Simple min/max clamping in RGB space
    var min_c = current_rgb;
    var max_c = current_rgb;

    let offsets = array<vec2<f32>, 4>(
        vec2<f32>(1.0, 0.0),
        vec2<f32>(-1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, -1.0)
    );

    for (var i = 0; i < 4; i++) {
        let s = textureSample(current_frame, tex_sampler, uv + offsets[i] * params.texel_size).rgb;
        min_c = min(min_c, s);
        max_c = max(max_c, s);
    }

    history_rgb = clamp(history_rgb, min_c, max_c);

    let blend = select(0.0, params.feedback_factor, in_bounds);
    return vec4<f32>(mix(current_rgb, history_rgb, blend), 1.0);
}

// Quality mode - variance clipping with wider gamma
@fragment
fn fs_main_quality(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let motion = textureSample(motion_vectors, tex_sampler, uv).rg;
    let history_uv = uv - motion;
    let in_bounds = all(history_uv >= vec2<f32>(0.0)) && all(history_uv <= vec2<f32>(1.0));

    let current_rgb = textureSample(current_frame, tex_sampler, uv).rgb;
    var history_rgb = textureSample(history_frame, tex_sampler, history_uv).rgb;

    // Full variance clipping in YCoCg
    let current_ycocg = rgb_to_ycocg(tonemap(current_rgb));
    var history_ycocg = rgb_to_ycocg(tonemap(history_rgb));

    history_ycocg = variance_clip_ycocg(history_ycocg, uv);
    history_rgb = inverse_tonemap(ycocg_to_rgb(history_ycocg));
    history_rgb = max(history_rgb, vec3<f32>(0.0));

    // Full luminance-weighted blend
    var result = taa_blend(current_rgb, history_rgb);

    if !in_bounds {
        result = current_rgb;
    }

    return vec4<f32>(result, 1.0);
}
