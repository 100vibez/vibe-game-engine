// The depth of the volume of the air (ADR-0072), for the pass that fills it and the shaders
// that read it.

// The distance from the camera that the last slices of the volume reach, in kilometres.
const AIR_RANGE: f32 = 32.0;

/// The distance from the camera of the middle of a slice, in kilometres. The slices are
/// closer together near the camera, with the square of their number (Hillaire 2020).
fn air_slice_distance(slice: u32, slices: u32) -> f32 {
    let w = (f32(slice) + 0.5) / f32(slices);
    return AIR_RANGE * w * w;
}

/// The place along the slices, from 0 to 1, of a distance in kilometres.
fn air_slice_place(distance: f32) -> f32 {
    return sqrt(max(distance, 0.0) / AIR_RANGE);
}
