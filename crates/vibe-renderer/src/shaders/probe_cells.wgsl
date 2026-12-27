// The cells of the probes at the surfaces around the camera (ADR-0191), as `gi/surfaces.rs` has them.

// The width of a cell of level 0, in metres.
const FIRST_SPACING: f32 = 1.0;
// Where the corners of the cells begin, in metres.
const LATTICE_AT: vec3<f32> = vec3<f32>(0.37, 0.41, 0.33);
// The width of a cell as a part of its distance from the camera, and of the width of a room.
const PART_OF_DISTANCE: f32 = 0.08;
const PART_OF_WIDTH: f32 = 0.34;
// The coarsest level.
const LAST_LEVEL: u32 = 10u;

fn surface_spacing(level: u32) -> f32 {
    return FIRST_SPACING * f32(1u << level);
}

/// The level of a cell so far from the camera.
fn level_of_distance(away: f32) -> u32 {
    return min(u32(ceil(log2(max(away * PART_OF_DISTANCE / FIRST_SPACING, 1.0)))), LAST_LEVEL);
}
