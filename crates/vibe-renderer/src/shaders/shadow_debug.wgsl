@group(0) @binding(0) var csm_atlas: texture_depth_2d;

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

fn cascade_color(tile_index: u32) -> vec3<f32> {
    let colors = array<vec3<f32>, 4>(
        vec3<f32>(1.0, 0.25, 0.25),
        vec3<f32>(0.25, 1.0, 0.35),
        vec3<f32>(0.25, 0.55, 1.0),
        vec3<f32>(1.0, 1.0, 0.35),
    );
    return colors[min(tile_index, 3u)];
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(1.0));

    let dims = vec2<i32>(textureDimensions(csm_atlas));
    let coord = vec2<i32>(
        i32(uv.x * f32(dims.x - 1)),
        i32(uv.y * f32(dims.y - 1)),
    );
    let depth = textureLoad(csm_atlas, coord, 0);
    let value = 1.0 - depth;

    let tile_x = select(0u, 1u, uv.x >= 0.5);
    let tile_y = select(0u, 1u, uv.y >= 0.5);
    let tile_index = tile_x + tile_y * 2u;

    var color = cascade_color(tile_index) * value;

    let border = abs(uv.x - 0.5) < 0.002 || abs(uv.y - 0.5) < 0.002;
    if border {
        color = vec3<f32>(1.0);
    }

    return vec4<f32>(color, 1.0);
}
