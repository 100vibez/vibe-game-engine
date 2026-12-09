// Text on the screen: one quad per glyph, its coverage read from the atlas pixel by pixel.
// An outline is the largest coverage within its width around a pixel.

struct Screen {
    size: vec2<f32>,
    _padding: vec2<f32>,
}

@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct Glyph {
    // Top left corner and size of the glyph picture on the screen, in pixels.
    @location(0) rect: vec4<f32>,
    // Top left corner of the picture in the atlas, in texels.
    @location(1) atlas_origin: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) outline_color: vec4<f32>,
    // Width of the outline in pixels.
    @location(4) outline: f32,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    // Position inside the glyph picture, in pixels.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) picture: vec4<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) outline_color: vec4<f32>,
    @location(4) @interpolate(flat) outline: f32,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, glyph: Glyph) -> VertexOutput {
    // Two triangles of the same winding: corners 0, 1, 2 and 1, 3, 2 of the quad.
    var corners = array<u32, 6>(0u, 1u, 2u, 1u, 3u, 2u);
    let quad = corners[index];
    let corner = vec2<f32>(f32(quad & 1u), f32(quad >> 1u));
    let margin = ceil(glyph.outline);
    let local = corner * (glyph.rect.zw + 2.0 * margin) - margin;
    let pixel = glyph.rect.xy + local;
    let ndc = vec2<f32>(pixel.x / screen.size.x * 2.0 - 1.0, 1.0 - pixel.y / screen.size.y * 2.0);

    var out: VertexOutput;
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.local = local;
    out.picture = vec4<f32>(glyph.atlas_origin, glyph.rect.zw);
    out.color = glyph.color;
    out.outline_color = glyph.outline_color;
    out.outline = glyph.outline;
    return out;
}

// Coverage of one pixel of the picture; nothing outside it.
fn coverage(picture: vec4<f32>, pixel: vec2<i32>) -> f32 {
    let size = vec2<i32>(picture.zw);
    if (pixel.x < 0 || pixel.y < 0 || pixel.x >= size.x || pixel.y >= size.y) {
        return 0.0;
    }
    return textureLoad(atlas, vec2<i32>(picture.xy) + pixel, 0).r;
}

fn outline_coverage(in: VertexOutput, pixel: vec2<i32>) -> f32 {
    let radius = i32(ceil(in.outline));
    // A disc of the outline's width around the pixel's centre, reaching the pixels it touches.
    let reach = (in.outline + 0.5) * (in.outline + 0.5);
    var cover = 0.0;
    for (var dy = -radius; dy <= radius; dy++) {
        for (var dx = -radius; dx <= radius; dx++) {
            if (f32(dx * dx + dy * dy) <= reach) {
                cover = max(cover, coverage(in.picture, pixel + vec2<i32>(dx, dy)));
            }
        }
    }
    // The edges of glyphs are partly covered: an outline as solid as the glyph needs twice
    // their coverage.
    return min(cover * 2.0, 1.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(floor(in.local));
    let text = in.color.a * coverage(in.picture, pixel);
    var outline = 0.0;
    if (in.outline > 0.0) {
        outline = in.outline_color.a * outline_coverage(in, pixel) * (1.0 - text);
    }
    // Premultiplied alpha: the text over its outline.
    let rgb = in.color.rgb * text + in.outline_color.rgb * outline;
    return vec4<f32>(rgb, text + outline);
}
