// Screen-Space Ambient Occlusion (SSAO) Shader
//
// This shader implements SSAO using a hemisphere sampling approach.
// For each pixel, it samples a hemisphere of points around the surface
// and checks for occlusion by nearby geometry.
//
// References:
// - John Chapman's SSAO Tutorial
// - Learn OpenGL: SSAO

// ============================================================================
// Constants
// ============================================================================

const PI: f32 = 3.14159265359;
const MAX_SAMPLES: u32 = 64u;

// ============================================================================
// Uniform Structures
// ============================================================================

struct SsaoParams {
    // Sample kernel (xyz = direction, w = unused)
    samples: array<vec4<f32>, 64>,
    // Number of samples to use
    sample_count: u32,
    // Sample radius in view space
    radius: f32,
    // Depth bias to prevent self-occlusion
    bias: f32,
    // AO intensity multiplier
    intensity: f32,
    // Scale factor for noise texture (screen_size / noise_size)
    noise_scale: vec2<f32>,
    // Padding for alignment
    _padding: vec2<f32>,
}

struct CameraUniform {
    // Projection matrix
    proj: mat4x4<f32>,
    // Inverse projection matrix
    inverse_proj: mat4x4<f32>,
    // Near plane distance
    near: f32,
    // Far plane distance
    far: f32,
    // Padding
    _padding: vec2<f32>,
}

// ============================================================================
// Bind Groups
// ============================================================================

@group(0) @binding(0) var depth_texture: texture_depth_2d;
@group(0) @binding(1) var normal_texture: texture_2d<f32>;
@group(0) @binding(2) var noise_texture: texture_2d<f32>;
@group(0) @binding(3) var point_sampler: sampler;
@group(0) @binding(4) var repeat_sampler: sampler;
@group(0) @binding(5) var<uniform> params: SsaoParams;
@group(0) @binding(6) var<uniform> camera: CameraUniform;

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
    // Vertex 0: (-1, -1), UV (0, 1)
    // Vertex 1: (3, -1), UV (2, 1)
    // Vertex 2: (-1, 3), UV (0, -1)
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);

    out.position = vec4<f32>(x, y, 0.0, 1.0);
    // UV coordinates: x maps to [0, 2], y maps to [1, -1] then to [0, 2]
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);

    return out;
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Linearize depth from the depth buffer.
/// Converts from [0, 1] non-linear depth to view-space Z (negative values).
fn linearize_depth(depth: f32) -> f32 {
    let z_ndc = depth * 2.0 - 1.0;
    return (2.0 * camera.near * camera.far) / (camera.far + camera.near - z_ndc * (camera.far - camera.near));
}

/// Reconstruct view-space position from UV coordinates and depth.
fn reconstruct_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    // Convert UV to NDC ([-1, 1])
    let ndc_x = uv.x * 2.0 - 1.0;
    let ndc_y = (1.0 - uv.y) * 2.0 - 1.0; // Flip Y for correct orientation

    // Create clip-space position
    let clip_pos = vec4<f32>(ndc_x, ndc_y, depth, 1.0);

    // Transform to view space using inverse projection
    var view_pos = camera.inverse_proj * clip_pos;
    view_pos = view_pos / view_pos.w;

    return view_pos.xyz;
}

/// Sample depth at UV coordinates.
fn sample_depth(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(depth_texture, point_sampler, uv, 0.0);
}

// ============================================================================
// Fragment Shader
// ============================================================================

@fragment
fn fs_main(in: VertexOutput) -> @location(0) f32 {
    // Sample depth at current pixel
    let depth = sample_depth(in.uv);

    // Early out for far plane (sky)
    if depth >= 1.0 {
        return 1.0;
    }

    // Reconstruct view-space position
    let position = reconstruct_position(in.uv, depth);

    // Sample world-space normal and convert from [0, 1] to [-1, 1]
    let normal_sample = textureSampleLevel(normal_texture, point_sampler, in.uv, 0.0);
    let normal = normalize(normal_sample.xyz * 2.0 - 1.0);

    // Sample noise texture to get random rotation vector
    let noise_uv = in.uv * params.noise_scale;
    let noise_sample = textureSampleLevel(noise_texture, repeat_sampler, noise_uv, 0.0);
    // Noise stores rotation as normalized 2D vector
    let random_vec = vec3<f32>(noise_sample.x * 2.0 - 1.0, noise_sample.y * 2.0 - 1.0, 0.0);

    // Create TBN matrix for hemisphere orientation
    // Gram-Schmidt process to create orthonormal basis
    let tangent = normalize(random_vec - normal * dot(random_vec, normal));
    let bitangent = cross(normal, tangent);
    let TBN = mat3x3<f32>(tangent, bitangent, normal);

    // Accumulate occlusion
    var occlusion = 0.0;
    let sample_count = min(params.sample_count, MAX_SAMPLES);

    for (var i = 0u; i < sample_count; i = i + 1u) {
        // Get sample from kernel and transform to view space
        let sample_dir = TBN * params.samples[i].xyz;
        let sample_pos = position + sample_dir * params.radius;

        // Project sample position to screen space
        let proj_sample = camera.proj * vec4<f32>(sample_pos, 1.0);
        var sample_uv = proj_sample.xy / proj_sample.w;
        sample_uv = sample_uv * 0.5 + 0.5;
        // Flip Y for texture coordinates
        sample_uv.y = 1.0 - sample_uv.y;

        // Skip samples outside screen bounds
        if sample_uv.x < 0.0 || sample_uv.x > 1.0 || sample_uv.y < 0.0 || sample_uv.y > 1.0 {
            continue;
        }

        // Sample depth at projected position
        let sample_depth = sample_depth(sample_uv);

        // Reconstruct position at sampled depth
        let sample_view_pos = reconstruct_position(sample_uv, sample_depth);

        // Range check: only consider samples within the radius
        let range_check = smoothstep(0.0, 1.0, params.radius / abs(position.z - sample_view_pos.z));

        // Check if sample is occluded (geometry is in front of sample)
        // sample_view_pos.z is more negative (closer to camera) than sample_pos.z + bias
        let is_occluded = select(0.0, 1.0, sample_view_pos.z >= sample_pos.z + params.bias);

        occlusion = occlusion + is_occluded * range_check;
    }

    // Normalize and invert (1.0 = no occlusion, 0.0 = full occlusion)
    let ao = 1.0 - (occlusion / f32(sample_count)) * params.intensity;

    // Clamp to valid range
    return clamp(ao, 0.0, 1.0);
}
