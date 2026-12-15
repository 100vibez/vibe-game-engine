// Brings the light of the picture from the size that is drawn to the size of the display.
//
// `fs_main` is a plain filter between the four nearest pixels. Temporal upscaling will do this
// better, with the samples of former frames. `fs_nearest` shows a fixed view by a whole factor:
// the triangle covers the part of the display that the viewport gives the picture.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// One triangle that covers the whole viewport.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: VertexOutput;
    out.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSampleLevel(source, source_sampler, in.uv, 0.0);
}

// Each pixel of the display takes the pixel of the picture that it lies in. The middle of a
// pixel of the display is never on an edge of one of the picture when the factor is whole.
@fragment
fn fs_nearest(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = textureDimensions(source);
    let texel = min(vec2<u32>(in.uv * vec2<f32>(size)), size - vec2<u32>(1u));
    return textureLoad(source, texel, 0);
}
