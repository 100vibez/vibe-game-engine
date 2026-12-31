// Directions on a sphere, stored as places on a square. Joined to every shader that needs it.

/// Unfolds a sphere to a square from -1 to 1 (octahedral map, Cigolle et al. 2014).
fn oct_encode(direction: vec3<f32>) -> vec2<f32> {
    let v = direction / (abs(direction.x) + abs(direction.y) + abs(direction.z));
    let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
    return select((1.0 - abs(v.yx)) * signs, v.xy, v.z >= 0.0);
}

/// Below this the steps of a half float stay as wide as they are there: `TINY_STEPS` to 1.
const SMALLEST_FULL: f32 = 1.0 / 16384.0;
const TINY_STEPS: f32 = 16777216.0;

/// A size below `SMALLEST_FULL` in steps of a half float: whole ones and halves, and a quarter
/// for whatever is over. That is all that a card looks at when it rounds, so it rounds what is
/// made of it as it rounds the size.
fn in_tiny_steps(size: f32) -> f32 {
    let halves = size * TINY_STEPS * 2.0;
    let whole = floor(halves);
    return (whole + select(0.0, 0.5, halves > whole)) * 0.5;
}

/// The shape's normal, folded, with the mark of a surface that the reflections of the screen
/// leave out (REQ-RND-175): its first number is further from 0 than 1 is. The G-buffer keeps it
/// in half floats, and the mark takes no step from it, for a smooth coat shows a single one.
/// Each range of sizes has as many steps in its new place, and goes over into the next where a
/// half float does, so it does not matter whether a card rounds or cuts off:
/// - from `SMALLEST_FULL` to 1: 2 to 32768, since a power of two moves only the exponent;
/// - from half of `SMALLEST_FULL`: 1.5 to 2;
/// - from 0: 40960 to 57344. At 1 they would begin without a mark.
fn with_left_out(place: vec2<f32>) -> vec2<f32> {
    let size = abs(place.x);
    let steps = in_tiny_steps(size);
    let tiny = select(1.0 + steps / 1024.0, 40960.0 + steps * 32.0, steps < 512.0);
    let marked = select(tiny, size * 32768.0, size >= SMALLEST_FULL);
    return vec2<f32>(select(-marked, marked, place.x >= 0.0), place.y);
}

/// Whether the shape's normal (zw) of the G-buffer's picture of normals has that mark.
fn is_left_out(stored: vec2<f32>) -> bool {
    return abs(stored.x) > 1.0;
}

/// The shape's normal (zw) of the G-buffer's picture of normals without the mark, if it has one.
fn flat_part(stored: vec2<f32>) -> vec2<f32> {
    if !is_left_out(stored) {
        return stored;
    }
    let marked = abs(stored.x);
    let tiny = select((marked - 1.0) * 1024.0, (marked - 40960.0) / 32.0, marked > 32768.0);
    let is_tiny = marked < 2.0 || marked > 32768.0;
    let size = select(marked / 32768.0, tiny / TINY_STEPS, is_tiny);
    return vec2<f32>(select(-size, size, stored.x >= 0.0), stored.y);
}

/// Folds a place on a square back to a direction.
fn oct_decode(place: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(place, 1.0 - abs(place.x) - abs(place.y));
    if v.z < 0.0 {
        let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
        v = vec3<f32>((1.0 - abs(v.yx)) * signs, v.z);
    }
    return normalize(v);
}
