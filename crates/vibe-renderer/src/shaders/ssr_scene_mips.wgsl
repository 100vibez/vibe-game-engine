// The smaller sizes of the scene's copy that the reflections read (#1030).
//
// Each size is the one before it at half the width and the height, filtered with the 13
// samples of Jimenez (*Next Generation Post Processing in Call of Duty: Advanced Warfare*,
// SIGGRAPH 2014), which the bloom uses too: a box of 2 x 2 alone draws a bright light in the
// largest sizes as a square. The resolve of the reflections reads the size as wide as the
// cone of the surface's lobe at the hit.

@group(0) @binding(0) var larger: texture_2d<f32>;
@group(0) @binding(1) var larger_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);
    out.position = vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, 1.0 - y);
    return out;
}

fn at(uv: vec2<f32>, texel: vec2<f32>, x: f32, y: f32) -> vec3<f32> {
    return textureSampleLevel(larger, larger_sampler, uv + texel * vec2<f32>(x, y), 0.0).rgb;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(larger));
    let uv = in.uv;
    // Four boxes of 2 x 2 around the middle, half of the weight; five boxes of 4 x 4 at the
    // corners and the middle, the other half.
    let inner = at(uv, texel, -1.0, -1.0) + at(uv, texel, 1.0, -1.0)
        + at(uv, texel, -1.0, 1.0) + at(uv, texel, 1.0, 1.0);
    let corners = at(uv, texel, -2.0, -2.0) + at(uv, texel, 2.0, -2.0)
        + at(uv, texel, -2.0, 2.0) + at(uv, texel, 2.0, 2.0);
    let sides = at(uv, texel, 0.0, -2.0) + at(uv, texel, -2.0, 0.0)
        + at(uv, texel, 2.0, 0.0) + at(uv, texel, 0.0, 2.0);
    let middle = at(uv, texel, 0.0, 0.0);
    let color = inner * 0.125 + corners * 0.03125 + sides * 0.0625 + middle * 0.125;
    return vec4<f32>(color, 1.0);
}
