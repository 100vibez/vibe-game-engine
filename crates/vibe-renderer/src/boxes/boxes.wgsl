// Boxes on the screen: one quad per box, with round corners and a border. The edge of the
// box and of its border is smoothed over one pixel.

struct Screen {
    size: vec2<f32>,
    _padding: vec2<f32>,
}

@group(0) @binding(0) var<uniform> screen: Screen;

struct Box {
    // Top left corner and size, in pixels.
    @location(0) rect: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) border_color: vec4<f32>,
    // The width of the border and the radius of the corners, in pixels.
    @location(3) shape: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    // Position from the centre of the box, in pixels.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) half_size: vec2<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) border_color: vec4<f32>,
    @location(4) @interpolate(flat) shape: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, box: Box) -> VertexOutput {
    // Two triangles of the same winding: corners 0, 1, 2 and 1, 3, 2 of the quad.
    var corners = array<u32, 6>(0u, 1u, 2u, 1u, 3u, 2u);
    let quad = corners[index];
    let corner = vec2<f32>(f32(quad & 1u), f32(quad >> 1u));
    let pixel = box.rect.xy + corner * box.rect.zw;
    let ndc = vec2<f32>(pixel.x / screen.size.x * 2.0 - 1.0, 1.0 - pixel.y / screen.size.y * 2.0);

    var out: VertexOutput;
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.half_size = box.rect.zw * 0.5;
    out.local = (corner - 0.5) * box.rect.zw;
    out.color = box.color;
    out.border_color = box.border_color;
    out.shape = box.shape;
    return out;
}

// The distance from the edge of a box with round corners: below zero inside.
fn distance_to_edge(local: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(local) - half_size + r;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let edge = distance_to_edge(in.local, in.half_size, in.shape.y);
    let inside = clamp(0.5 - edge, 0.0, 1.0);
    // The border is the part within its width of the edge.
    let border = clamp(edge + in.shape.x + 0.5, 0.0, 1.0) * step(0.0, in.shape.x - 0.001);
    let fill = in.color.a * (1.0 - border);
    let line = in.border_color.a * border;
    // Premultiplied alpha: the border over the fill.
    let rgb = in.color.rgb * fill + in.border_color.rgb * line;
    return vec4<f32>(rgb, fill + line) * inside;
}
