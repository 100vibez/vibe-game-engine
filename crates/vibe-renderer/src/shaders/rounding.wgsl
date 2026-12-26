// The end of the pass that writes the display: the film grain, then the noise before the
// picture is rounded to the steps of its target (REQ-RND-108, ADR-0188), then the form that
// the target stores. Tone mapping is that pass, or the pass after it where one follows.
//
// The shader that this is a part of has the tile of the noise as `rounding_tile`, and
// `rounding_numbers()`: the steps of the target from black to white, or 0 for no noise; the
// texel of the tile that the first pixel has, counted row after row; and 1 where the shader
// must encode to sRGB, 0 where the target does.

/// The texels of a side of the tile.
const ROUNDING_TILE: u32 = 64u;

/// What the target is given for a colour in light, with the `grain` of the pixel at `position`.
fn shown(color: vec3<f32>, grain: vec3<f32>, position: vec4<f32>) -> vec3<f32> {
    let numbers = rounding_numbers();
    let filmed = grained(color, grain);
    if numbers.x > 0.0 {
        // Rounded here, with noise before. A target that encodes on write gets the light of
        // the whole step, which it encodes to that step again.
        let stored = rounded(filmed, position, numbers.xy);
        if numbers.z > 0.5 {
            return stored;
        }
        return srgb_to_linear(stored);
    }

    // sRGB targets encode on write, other targets need it done here.
    if numbers.z > 0.5 {
        return linear_to_srgb(filmed);
    }
    return filmed;
}

/// A colour of the display as the target stores it: rounded here to a whole step, with noise
/// before, so that the rounding of the target itself changes nothing. `numbers` are the steps
/// of the target and the first texel of the tile.
fn rounded(light: vec3<f32>, position: vec4<f32>, numbers: vec2<f32>) -> vec3<f32> {
    let steps = numbers.x;
    let stored = linear_to_srgb(light) * steps;
    let first = u32(numbers.y);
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

/// Converts linear color to sRGB.
fn linear_to_srgb(linear: vec3<f32>) -> vec3<f32> {
    let cutoff = linear < vec3(0.0031308);
    let higher = vec3(1.055) * pow(linear, vec3(1.0 / 2.4)) - vec3(0.055);
    let lower = linear * vec3(12.92);
    return select(higher, lower, cutoff);
}

/// Converts sRGB color to linear.
fn srgb_to_linear(srgb: vec3<f32>) -> vec3<f32> {
    let cutoff = srgb < vec3(0.04045);
    let higher = pow((srgb + vec3(0.055)) / vec3(1.055), vec3(2.4));
    let lower = srgb / vec3(12.92);
    return select(higher, lower, cutoff);
}
