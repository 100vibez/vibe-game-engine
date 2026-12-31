// Directions on a sphere, stored as places on a square. Joined to every shader that needs it.

/// Unfolds a sphere to a square from -1 to 1 (octahedral map, Cigolle et al. 2014).
fn oct_encode(direction: vec3<f32>) -> vec2<f32> {
    let v = direction / (abs(direction.x) + abs(direction.y) + abs(direction.z));
    let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
    return select((1.0 - abs(v.yx)) * signs, v.xy, v.z >= 0.0);
}

/// The smallest number that a half float holds with all its digits. Below it the steps stay as
/// wide as they are there: a thousandth of it.
const SMALLEST_FULL: f32 = 1.0 / 16384.0;

/// The shape's normal, folded, with the mark of a surface that the reflections of the screen
/// leave out (REQ-RND-175): its first number is further from 0 than 1 is. The G-buffer keeps it
/// in half floats, and the mark takes no digit of them, nor does it change how one is rounded: a
/// power of two moves only the exponent. The numbers from `SMALLEST_FULL` to 1 go from 2 to 32768,
/// and those below it from 1 to 2, where a half float has as many steps. Zero takes the first
/// of those steps, since 1 itself is no mark.
fn with_left_out(place: vec2<f32>) -> vec2<f32> {
    let size = abs(place.x);
    let small = 1.0 + max(size / SMALLEST_FULL, 1.0 / 1024.0);
    let marked = select(small, size * 32768.0, size >= SMALLEST_FULL);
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
    let size = select((marked - 1.0) * SMALLEST_FULL, marked / 32768.0, marked >= 2.0);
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
