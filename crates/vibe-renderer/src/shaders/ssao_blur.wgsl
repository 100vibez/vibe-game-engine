// SSAO Bilateral Blur Shader
//
// This shader applies an edge-aware (bilateral) blur to the SSAO texture.
// The blur preserves edges by comparing depth values, preventing AO from
// bleeding across depth discontinuities (e.g., object edges).
//
// The blur is applied in two passes: horizontal and vertical (separable).

// ============================================================================
// Constants
// ============================================================================

// Blur kernel size (total samples = 2 * BLUR_KERNEL_SIZE + 1)
const BLUR_KERNEL_SIZE: i32 = 4;

// Depth threshold for edge detection
// Samples with depth difference greater than this are given less weight
const DEPTH_THRESHOLD: f32 = 0.1;

// ============================================================================
// Uniform Structures
// ============================================================================

struct BlurDirection {
    // Blur direction in screen space (texel step)
    direction: vec2<f32>,
    // Texel size (1/width, 1/height)
    texel_size: vec2<f32>,
}

// ============================================================================
// Bind Groups
// ============================================================================

@group(0) @binding(0) var ao_texture: texture_2d<f32>;
@group(0) @binding(1) var depth_texture: texture_depth_2d;
@group(0) @binding(2) var point_sampler: sampler;
@group(0) @binding(3) var<uniform> blur: BlurDirection;

// ============================================================================
// Vertex Shader - Full Screen Triangle
// ============================================================================

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Generate a full-screen triangle using vertex index
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);

    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);

    return out;
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Sample AO value at UV coordinates.
fn sample_ao(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(ao_texture, point_sampler, uv, 0.0).r;
}

/// Sample depth at UV coordinates.
fn sample_depth(uv: vec2<f32>) -> f32 {
    return textureSample(depth_texture, point_sampler, uv);
}

/// Gaussian weight function for blur.
fn gaussian_weight(offset: i32) -> f32 {
    // Pre-computed Gaussian weights for kernel size 4
    // sigma = 2.0, normalized
    let weights = array<f32, 5>(
        0.2270270270,  // center
        0.1945945946,  // offset 1
        0.1216216216,  // offset 2
        0.0540540541,  // offset 3
        0.0162162162   // offset 4
    );

    let abs_offset = abs(offset);
    if abs_offset <= 4 {
        return weights[abs_offset];
    }
    return 0.0;
}

/// Bilateral weight based on depth difference.
/// Returns a weight between 0 and 1 based on how similar the depths are.
fn bilateral_weight(center_depth: f32, sample_depth: f32) -> f32 {
    // 1 - depth is proportional to 1 / distance, so this difference means the
    // same at every distance.
    let center = 1.0 - center_depth;
    let depth_diff = abs(center - (1.0 - sample_depth)) / max(center, 1e-6);
    // Smooth falloff based on depth difference
    return exp(-depth_diff * depth_diff / (2.0 * DEPTH_THRESHOLD * DEPTH_THRESHOLD));
}

// ============================================================================
// Fragment Shader
// ============================================================================

@fragment
fn fs_main(in: VertexOutput) -> @location(0) f32 {
    let center_ao = sample_ao(in.uv);
    let center_depth = sample_depth(in.uv);

    // Early out for sky (far plane)
    if center_depth >= 1.0 {
        return 1.0;
    }

    var total_ao = 0.0;
    var total_weight = 0.0;

    // Sample along the blur direction
    for (var i = -BLUR_KERNEL_SIZE; i <= BLUR_KERNEL_SIZE; i = i + 1) {
        // Calculate sample UV
        let offset = blur.direction * f32(i);
        let sample_uv = in.uv + offset;

        // Skip out-of-bounds samples
        if sample_uv.x < 0.0 || sample_uv.x > 1.0 || sample_uv.y < 0.0 || sample_uv.y > 1.0 {
            continue;
        }

        // Sample AO and depth
        let ao = sample_ao(sample_uv);
        let depth = sample_depth(sample_uv);

        // Calculate combined weight: Gaussian * bilateral
        let g_weight = gaussian_weight(i);
        let b_weight = bilateral_weight(center_depth, depth);
        let weight = g_weight * b_weight;

        total_ao = total_ao + ao * weight;
        total_weight = total_weight + weight;
    }

    // Normalize by total weight
    if total_weight > 0.0 {
        return total_ao / total_weight;
    }

    return center_ao;
}
