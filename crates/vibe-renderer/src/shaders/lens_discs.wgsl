// The exact discs of bright pixels, added to what `lens.wgsl` gathered behind the focus.
// Lengths are in half pixels.

struct Params {
    size: vec2<f32>,
    half_size: vec2<f32>,
}
struct Disc {
    place: vec2<f32>,
    radius: f32,
    unused: f32,
    light: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> discs: array<Disc>;
@group(0) @binding(2) var layer: texture_2d<f32>;
// What is before the focus (a: its radius, 0 where there is nothing), the same gathered (a: how
// much it covers), and the largest radius before the focus around each tile (r).
@group(0) @binding(3) var near_layer: texture_2d<f32>;
@group(0) @binding(4) var near_gathered: texture_2d<f32>;
@group(0) @binding(5) var tiles: texture_2d<f32>;
@group(0) @binding(6) var nearest: sampler;

struct DiscVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) disc: vec3<f32>,
    @location(1) @interpolate(flat) light: vec3<f32>,
}
/// Half of the width of the soft edge, which has its middle at the radius.
const EDGE: f32 = 0.25;

/// Below this radius the pixels of a disc are counted, because their number is not the area.
const COUNTED: f32 = 4.0;

/// How much of the pixel at `away` from the middle a disc covers.
fn covered(away: f32, radius: f32) -> f32 {
    return saturate((radius - away) / (2.0 * EDGE) + 0.5);
}

/// By how much a disc has to be dimmed so that its pixels have the light of its area. Without
/// it, lamps with discs of one or two pixels got up to 1.18 times as bright as they are.
fn evened(place: vec2<f32>, radius: f32) -> f32 {
    if radius >= COUNTED { return 1.0; }
    let area = 3.1416 * radius * radius;
    let reach = ceil(radius + EDGE);
    let first = floor(place - reach) + 0.5;
    let side = i32(2.0 * reach) + 1;
    var pixels = 0.0;
    for (var i = 0; i < side * side; i++) {
        let pixel = first + vec2<f32>(f32(i % side), f32(i / side));
        pixels += covered(distance(pixel, place), radius);
    }
    return area / max(pixels, 1.0);
}

@vertex
fn vs(@builtin(vertex_index) index: u32, @builtin(instance_index) n: u32) -> DiscVertex {
    var corners = array<u32, 6>(0u, 1u, 2u, 1u, 3u, 2u);
    let quad = corners[index];
    var out: DiscVertex;
    // More were counted than there was room for.
    if n >= arrayLength(&discs) {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let d = discs[n];
    let corner = vec2<f32>(f32(quad & 1u), f32(quad >> 1u)) * 2.0 - 1.0;
    let at = (d.place + corner * (d.radius + 1.0)) / params.half_size;
    out.clip = vec4<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
    out.disc = vec3<f32>(d.place, d.radius);
    out.light = d.light.rgb * evened(d.place, d.radius);
    return out;
}

/// The side of a tile, and the least blur before the focus that is gathered, as in `lens.wgsl`.
const TILE: i32 = 8;
const NEAR: f32 = 0.5;

/// How much of a place is covered by something before the focus, in the sharp picture.
fn near_at(place: vec2<f32>) -> f32 {
    let uv = place / params.half_size;
    let near = textureGather(3, near_layer, nearest, uv);
    // A half pixel that also has something behind the focus is at the edge of the near thing.
    let behind = textureGather(3, layer, nearest, uv);
    let edge = select(vec4<f32>(1.0), vec4<f32>(0.5), behind > vec4<f32>(0.0));
    let there = select(vec4<f32>(0.0), edge, near > vec4<f32>(0.0));
    // In the order of a gather: from the lower left against the clock.
    let f = fract(place - 0.5);
    let row = vec4<f32>(f.y, f.y, 1.0 - f.y, 1.0 - f.y);
    return dot(there, row * vec4<f32>(1.0 - f.x, f.x, f.x, 1.0 - f.x));
}

/// How much of a lamp is seen at a pixel of its disc, past what is before the focus.
///
/// A pixel of the disc is the lamp as one point of the lens sees it: `from_lens`, in parts of the
/// radius of the lens. Seen from there, a thing with a radius `r` before the focus stands `r` times
/// that away from where the middle of the lens sees it. The radius is the largest around.
fn past_near(at: vec2<f32>, from_lens: vec2<f32>) -> f32 {
    let r = textureLoad(tiles, vec2<i32>(at) / TILE, 0).r;
    if r <= NEAR { return 1.0; }
    // `combine` lays what is near over this. The lamp is either hidden or not, and not dimmed.
    let cover = textureLoad(near_gathered, vec2<i32>(at), 0).a;
    return (1.0 - near_at(at + from_lens * r)) / max(1.0 - cover, 1.0 / 16.0);
}

@fragment
fn fs(in: DiscVertex) -> @location(0) vec4<f32> {
    let away = length(in.clip.xy - in.disc.xy);
    let inside = covered(away, in.disc.z);
    if inside <= 0.0 { discard; }
    // A surface that is much nearer than the lamp hides it.
    let own = textureLoad(layer, vec2<i32>(in.clip.xy), 0).a;
    let seen = select(smoothstep(0.25, 0.75, own / in.disc.z), 1.0, own == 0.0);
    let past = past_near(in.clip.xy, (in.clip.xy - in.disc.xy) / in.disc.z);
    return vec4<f32>(in.light * inside * seen * past, 0.0);
}
