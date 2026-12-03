// Screen-space ambient occlusion at half the resolution of the picture.
//
// Looks at points in a hemisphere above the surface and counts how many of them
// are behind something. The result is kept together with the distance of the
// surface, so that the passes after this one need only one texture.

const MAX_SAMPLES: u32 = 64u;
// Larger than any distance, and small enough for a 16-bit float.
const SKY_DISTANCE: f32 = 65000.0;

struct SsaoParams {
    // Points in the hemisphere (xyz).
    samples: array<vec4<f32>, 64>,
    sample_count: u32,
    // Radius of the hemisphere, in world units.
    radius: f32,
    // Distance that a sample has to be behind a surface to count.
    bias: f32,
    intensity: f32,
}

struct CameraUniform {
    proj: mat4x4<f32>,
    inverse_proj: mat4x4<f32>,
    near: f32,
    far: f32,
    _padding: vec2<f32>,
}

@group(0) @binding(0) var depth_texture: texture_depth_2d;
@group(0) @binding(1) var normal_texture: texture_2d<f32>;
@group(0) @binding(2) var noise_texture: texture_2d<f32>;
@group(0) @binding(3) var<uniform> params: SsaoParams;
@group(0) @binding(4) var<uniform> camera: CameraUniform;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

/// View-space Z of a depth value. It does not depend on the place in the picture.
fn view_z(depth: f32) -> f32 {
    let m = camera.inverse_proj;
    return (m[2].z * depth + m[3].z) / (m[2].w * depth + m[3].w);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec2<f32> {
    let size = vec2<i32>(textureDimensions(depth_texture));
    let full_size = vec2<f32>(size);

    // Every result stands for one pixel of the picture, not for the average of four.
    let pixel = min(vec2<i32>(position.xy) * 2, size - vec2<i32>(1));
    let depth = textureLoad(depth_texture, pixel, 0);
    if depth >= 1.0 {
        return vec2<f32>(1.0, SKY_DISTANCE);
    }

    let uv = (vec2<f32>(pixel) + 0.5) / full_size;
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let view = camera.inverse_proj * clip;
    let origin = view.xyz / view.w;
    let normal = normalize(textureLoad(normal_texture, pixel, 0).xyz);

    // Turn the hemisphere by another angle in each pixel of a 4x4 block.
    let noise = textureLoad(noise_texture, vec2<i32>(position.xy) % 4, 0).xy;
    let direction = vec3<f32>(noise * 2.0 - 1.0, 0.0);
    let tangent = normalize(direction - normal * dot(direction, normal));
    let basis = mat3x3<f32>(tangent, cross(normal, tangent), normal);

    var occlusion = 0.0;
    let sample_count = min(params.sample_count, MAX_SAMPLES);
    for (var i = 0u; i < sample_count; i = i + 1u) {
        let point = origin + basis * params.samples[i].xyz * params.radius;
        let projected = camera.proj * vec4<f32>(point, 1.0);
        let sample_uv = projected.xy / projected.w * vec2<f32>(0.5, -0.5) + 0.5;
        if any(sample_uv < vec2<f32>(0.0)) || any(sample_uv >= vec2<f32>(1.0)) {
            continue;
        }
        let sample_depth = textureLoad(depth_texture, vec2<i32>(sample_uv * full_size), 0);
        let surface_z = view_z(sample_depth);
        // Surfaces further away than the radius belong to something else.
        let in_range = smoothstep(0.0, 1.0, params.radius / abs(origin.z - surface_z));
        occlusion += select(0.0, in_range, surface_z >= point.z + params.bias);
    }

    let visible = 1.0 - occlusion / f32(sample_count) * params.intensity;
    return vec2<f32>(clamp(visible, 0.0, 1.0), min(-origin.z, SKY_DISTANCE));
}
