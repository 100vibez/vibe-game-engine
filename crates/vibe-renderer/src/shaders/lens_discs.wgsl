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

struct DiscVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) disc: vec3<f32>,
    @location(1) @interpolate(flat) light: vec3<f32>,
}
/// Half of the width of the soft edge, which has its middle at the radius.
const EDGE: f32 = 0.25;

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
    out.light = d.light.rgb;
    return out;
}

@fragment
fn fs(in: DiscVertex) -> @location(0) vec4<f32> {
    let away = length(in.clip.xy - in.disc.xy);
    let inside = saturate((in.disc.z - away) / (2.0 * EDGE) + 0.5);
    if inside <= 0.0 { discard; }
    // A surface that is much nearer than the lamp hides it.
    let own = textureLoad(layer, vec2<i32>(in.clip.xy), 0).a;
    let seen = select(smoothstep(0.25, 0.75, own / in.disc.z), 1.0, own == 0.0);
    return vec4<f32>(in.light * inside * seen, 0.0);
}
