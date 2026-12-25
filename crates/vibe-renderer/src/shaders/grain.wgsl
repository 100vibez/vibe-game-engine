// The film grain (REQ-RND-101, ADR-0180), for the last pass that draws the picture. A pass
// without it has `grain_none.wgsl` in its place.

struct GrainParams {
    /// How far grain of the spread 1 in the tile moves a value of the display.
    strength: f32,
    /// 1 / the pixels at the edge of a block in which it goes over into the next.
    fade: f32,
    /// The number of the first block of the picture, another one for each pattern.
    first_block: vec2<u32>,
    /// 1 when the colours of this pass are values of the display, 0 when they are light.
    encoded: u32,
}

@group(2) @binding(0) var<uniform> grain_params: GrainParams;
/// Random numbers around 0 for red, green and blue, softened to the size of a grain.
@group(2) @binding(1) var grain_tile: texture_2d<f32>;

const GRAIN_TILE: u32 = 256u;
const GRAIN_BLOCK: u32 = 128u;

/// The grain of a block, from a random place of the tile. By chance it is mirrored to a side
/// and upside down, so that its shapes are hard to see twice.
fn grain_of(block: vec2<u32>, inside: vec2<u32>) -> vec3<f32> {
    var random = (block.x + block.y * 4099u) * 2654435769u;
    random ^= random >> 15u;
    random *= 2246822519u;
    random ^= random >> 13u;
    let mirrored = vec2(random >> 8u, random >> 9u) & vec2(1u);
    let place = vec2(random >> 16u, random >> 24u) + (inside ^ (vec2(0u) - mirrored));
    return textureLoad(grain_tile, place & vec2(GRAIN_TILE - 1u), 0).rgb;
}

/// The grain of a pixel. A pass calls it before all else: read first, the grain costs a third
/// of what it costs where it is used. The first pixels of a block go over from the block
/// before, so that no edge shows. The squares of the parts add up to 1: the spread stays.
fn grain_here(position: vec4<f32>) -> vec3<f32> {
    let pixel = vec2<u32>(position.xy);
    let block = pixel / GRAIN_BLOCK + grain_params.first_block;
    let inside = pixel % GRAIN_BLOCK;
    let grain = grain_of(block, inside);
    let part = min((vec2<f32>(inside) + 0.5) * grain_params.fade, vec2(1.0));
    if min(part.x, part.y) >= 1.0 {
        return grain;
    }
    let own = sin(part * 1.5707963);
    let other = cos(part * 1.5707963);
    let next = vec2(GRAIN_BLOCK, 0u);
    let left = grain_of(block - vec2(1u, 0u), inside + next.xy);
    let above = grain_of(block - vec2(0u, 1u), inside + next.yx);
    let corner = grain_of(block - vec2(1u, 1u), inside + next.xx);
    return own.y * (grain * own.x + left * other.x)
        + other.y * (above * own.x + corner * other.x);
}

/// A colour of the picture with `grain`: none in black and in white, most between them.
fn grained(color: vec3<f32>, grain: vec3<f32>) -> vec3<f32> {
    let encoded = grain_params.encoded != 0u;
    // The root of the light is near the value of the display, and much cheaper.
    let value = select(sqrt(color), color, encoded);
    let most = (value - value * value) * min(value * 6.0 + 0.1, vec3(1.0));
    let with_grain = saturate(value + grain * most * grain_params.strength);
    return select(with_grain * with_grain, with_grain, encoded);
}
