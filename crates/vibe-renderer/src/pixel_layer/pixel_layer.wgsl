// A picture of a fixed size shown over a target, as a fixed view is shown: each pixel of the
// target in the rectangle takes the pixel of the picture that it lies in, or, when the picture
// is made smaller, the four nearest mixed. The picture holds premultiplied alpha.

struct Place {
    // Left, top, width and height of the picture on the target, in pixels.
    rect: vec4<f32>,
    // Width and height of the target, in pixels.
    target_size: vec2<f32>,
    _padding: vec2<f32>,
}

@group(0) @binding(0) var<uniform> place: Place;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var mixing: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    // Position in the picture, from 0 to 1.
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    // Two triangles of the same winding: corners 0, 1, 2 and 1, 3, 2 of the quad.
    var corners = array<u32, 6>(0u, 1u, 2u, 1u, 3u, 2u);
    let quad = corners[index];
    let corner = vec2<f32>(f32(quad & 1u), f32(quad >> 1u));
    let pixel = place.rect.xy + corner * place.rect.zw;
    let size = place.target_size;
    var out: VertexOutput;
    out.position = vec4<f32>(pixel.x / size.x * 2.0 - 1.0, 1.0 - pixel.y / size.y * 2.0, 0.0, 1.0);
    out.uv = corner;
    return out;
}

// The middle of a pixel of the target is never on an edge of a pixel of the picture when the
// factor is whole.
@fragment
fn fs_nearest(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = textureDimensions(picture);
    let texel = min(vec2<u32>(in.uv * vec2<f32>(size)), size - vec2<u32>(1u));
    return textureLoad(picture, texel, 0);
}

@fragment
fn fs_mixed(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSampleLevel(picture, mixing, in.uv, 0.0);
}
