// Pack alpha from the base-colour view actually used by raster drawing, at LOD zero.
// Four consecutive texels share a word. Each invocation owns its entire destination word.
struct Pack {
    offset: u32,
    width: u32,
    height: u32,
    stride: u32,
}
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> destination: array<u32>;
@group(0) @binding(2) var<uniform> params: Pack;

@compute @workgroup_size(64)
fn pack_alpha(@builtin(global_invocation_id) id: vec3u) {
    let word = id.x + id.y * params.stride;
    let first = word * 4u;
    let count = params.width * params.height;
    if first >= count { return; }
    var packed = 0u;
    for (var byte = 0u; byte < 4u && first + byte < count; byte++) {
        let texel = first + byte;
        let position = vec2i(i32(texel % params.width), i32(texel / params.width));
        let alpha = u32(round(clamp(textureLoad(source, position, 0).a, 0.0, 1.0) * 255.0));
        packed |= alpha << (byte * 8u);
    }
    destination[params.offset + word] = packed;
}
