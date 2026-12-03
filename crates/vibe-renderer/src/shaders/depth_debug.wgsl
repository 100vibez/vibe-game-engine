// Depth debug visualization shader.

@group(0) @binding(0) var depth_texture: texture_depth_2d;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(2.0, 1.0),
        vec2<f32>(0.0, -1.0),
    );

    var out: VsOut;
    out.position = vec4<f32>(positions[vertex_index], 0.0, 1.0);
    out.uv = uvs[vertex_index];
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dims = textureDimensions(depth_texture);
    let uv = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let coord_f = uv * vec2<f32>(dims);
    let coord = clamp(vec2<i32>(coord_f), vec2<i32>(0), vec2<i32>(i32(dims.x - 1u), i32(dims.y - 1u)));
    let depth = textureLoad(depth_texture, coord, 0);
    // 1 - depth is proportional to 1 / distance, which is almost black beyond a
    // few metres. The cube root spreads it out.
    let value = pow(1.0 - depth, 1.0 / 3.0);
    return vec4<f32>(vec3<f32>(value), 1.0);
}
