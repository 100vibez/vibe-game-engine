// One level of detail gives way to another (REQ-RND-155, ADR-0226). For a short time both are
// drawn, each in the pixels that the other leaves out. How far that has come is in the number of
// the row that also holds the clear coat, above its 17 bits (`ModelUniformPbr::set_change`): the
// part of the pixels that the new level has, in 64 steps, and whether this one is the old one.
// 0 is an object that is all there.

// Whether every object is drawn whole. The capture of a reflection probe or of a mirrored view has
// levels of its own, and the change that the camera sees has no place there.
override WHOLE_LEVELS: bool = false;

/// Whether the object leaves the pixel at `place` to the other level.
fn is_left_to_other_level(packed: f32, place: vec2<f32>) -> bool {
    let change = u32(packed) >> 17u;
    if WHOLE_LEVELS || change == 0u {
        return false;
    }
    // A pattern without lumps (Jimenez 2014, interleaved gradient noise).
    let threshold = fract(52.9829189 * fract(dot(floor(place), vec2<f32>(0.06711056, 0.00583715))));
    let is_new = threshold < f32(change & 63u) / 64.0;
    return is_new == (change >= 64u);
}
