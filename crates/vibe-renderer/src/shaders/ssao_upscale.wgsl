// Brings ambient occlusion to the resolution of the picture.
//
// Each pixel mixes the four results around it, and prefers those on a surface
// at its own distance. Edges stay as sharp as in the picture.

struct CameraUniform {
    proj: mat4x4<f32>,
    inverse_proj: mat4x4<f32>,
    near: f32,
    far: f32,
    _padding: vec2<f32>,
}

@group(0) @binding(0) var<uniform> camera: CameraUniform;
// Occlusion (x) and distance (y), at half the resolution.
@group(0) @binding(1) var occlusion_texture: texture_2d<f32>;
@group(0) @binding(2) var depth_texture: texture_depth_2d;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) f32 {
    let pixel = vec2<i32>(position.xy);
    let depth = textureLoad(depth_texture, pixel, 0);
    if depth >= 1.0 {
        return 1.0;
    }
    let m = camera.inverse_proj;
    let distance = -(m[2].z * depth + m[3].z) / (m[2].w * depth + m[3].w);

    // Results belong to the pixels with even coordinates.
    let last = vec2<i32>(textureDimensions(occlusion_texture)) - vec2<i32>(1);
    // At the full resolution, there is nothing to bring up.
    let full = all(textureDimensions(occlusion_texture) == textureDimensions(depth_texture));
    if full {
        return textureLoad(occlusion_texture, pixel, 0).x;
    }
    let base = pixel / 2;
    let between = vec2<f32>(pixel % 2) * 0.5;

    var sum = 0.0;
    var weights = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let offset = vec2<i32>(i & 1, i >> 1u);
        let value = textureLoad(occlusion_texture, min(base + offset, last), 0).xy;
        let mixed = mix(vec2<f32>(1.0) - between, between, vec2<f32>(offset));
        let difference = (value.y - distance) / distance;
        // Without a similar surface, the closest one wins.
        let weight = mixed.x * mixed.y / (1e-4 + difference * difference);
        sum += value.x * weight;
        weights += weight;
    }
    return sum / weights;
}
