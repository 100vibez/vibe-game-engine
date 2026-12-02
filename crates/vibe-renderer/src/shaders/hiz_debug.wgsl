struct HizDebugParams {
    mip_level: u32,
    _padding0: u32,
    _padding1: u32,
    _padding2: u32,
}

@group(0) @binding(0) var hiz_texture: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: HizDebugParams;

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
    let mip = i32(params.mip_level);
    let dims_u = textureDimensions(hiz_texture, mip);
    let dims = vec2<i32>(i32(dims_u.x), i32(dims_u.y));
    let uv = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let coord_f = uv * vec2<f32>(dims_u);
    let coord = clamp(vec2<i32>(coord_f), vec2<i32>(0), dims - vec2<i32>(1));
    let depth = textureLoad(hiz_texture, coord, mip).r;
    // Same brightness as the depth view
    let value = pow(1.0 - depth, 1.0 / 3.0);
    return vec4<f32>(vec3<f32>(value), 1.0);
}
