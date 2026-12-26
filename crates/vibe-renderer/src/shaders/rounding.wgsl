// The noise before the picture is rounded to the steps of its target (REQ-RND-108, ADR-0188),
// for the tone mapping pass, which is the first that writes into a target of whole numbers.

/// Numbers from 0 to 1, spread evenly at every level (`rounding/mask.rs`). Red, green and
/// blue of a pixel get the same number, so that a grey stays grey in every pixel.
@group(0) @binding(5) var rounding_tile: texture_2d<f32>;

/// The texels of a side of the tile.
const ROUNDING_TILE: u32 = 64u;

/// A colour of the display as the target stores it: rounded here to a whole step, with noise
/// before, so that the rounding of the target itself changes nothing.
fn rounded(light: vec3<f32>, position: vec4<f32>) -> vec3<f32> {
    let steps = params.rounding_steps;
    let stored = linear_to_srgb(light) * steps;
    let first = u32(params.rounding_first);
    let place = vec2<u32>(position.xy) + vec2(first % ROUNDING_TILE, first / ROUNDING_TILE);
    let texel = textureLoad(rounding_tile, place & vec2(ROUNDING_TILE - 1u), 0).r;
    // The middle of each of the 256 values that a texel can have, from -1 to 1.
    let even = (texel * 255.0 + 0.5) / 128.0 - 1.0;
    // Triangular noise of one step to each side: after it the rounding adds the same spread to
    // every colour, whatever part of a step the colour has. Within half a step of black and of
    // white such noise would leave the range. There the noise is even and half a step to each
    // side, which keeps the mean as well, and black and white stay what they are.
    let triangular = sign(even) * (1.0 - sqrt(1.0 - abs(even)));
    let inside = min(stored, steps - stored) >= vec3(0.5);
    let noise = select(vec3(even * 0.5), vec3(triangular), inside);
    return floor(stored + noise + 0.5) / steps;
}
