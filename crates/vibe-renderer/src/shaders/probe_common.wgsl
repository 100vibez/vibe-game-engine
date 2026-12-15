// What all shaders with probes have in common. They declare
// `var<uniform> probe_grid: ProbeGrid`.

struct ProbeGrid {
    // Cell of the first probe, in units of the spacing.
    first_cell: vec3<i32>,
    // Distance between probes, in world units.
    spacing: f32,
    count: vec3<i32>,
    // The epoch in which the scene of the rays changed last. A probe measured before it
    // begins anew.
    scene_epoch: u32,
    // The probes that are measured in this frame.
    first_probe: u32,
    update_count: u32,
    rays: u32,
    // Goes up when the light or the scene changes.
    epoch: u32,
    // Probes measured since the scene of the rays changed, before this frame, and the first
    // probe measured after the change. They count the measurements of each probe.
    measured: u32,
    scene_first: u32,
}

struct ProbeState {
    // Place in its cell, in units of the spacing.
    offset: vec3<f32>,
    // How often it was measured.
    samples: f32,
    // The cell that it was measured for.
    cell: vec3<i32>,
    // Bit 0: it is of use. Bits 1 to 3: how often it was moved. The rest is the epoch.
    flags: u32,
}

// Pixels of a probe, with one on each side that repeats the opposite edge.
const PROBE_LIGHT_SIZE: f32 = 8.0;
const PROBE_DEPTH_SIZE: f32 = 16.0;
const PROBE_COLUMNS: u32 = 64u;
// The distance of the back of a face that a probe lies on, as a ray stores it.
const TOUCHING: f32 = 1e-6;
// The bits of the epoch in the flags of a probe.
const EPOCH_MASK: u32 = 0xfffffffu;
// How often a probe counts as measured after the light changed. It goes on from what it
// knew, but follows the new light quickly.
const SAMPLES_AFTER_CHANGE: f32 = 4.0;

/// The cell that a probe stands for, while the grid is where it is. Cells keep their place
/// in the buffers while the grid moves with the camera.
fn cell_of_probe(index: u32) -> vec3<i32> {
    let count = probe_grid.count;
    let i = i32(index);
    let wrapped = vec3<i32>(i % count.x, (i / count.x) % count.y, i / (count.x * count.y));
    let first = probe_grid.first_cell;
    return first + (((wrapped - first) % count) + count) % count;
}

/// Whether a probe begins anew in this measurement: it was measured for another cell, or
/// before the scene of the rays changed, or never. It then forgets its place, its light and
/// its depths, so that what it measures depends on the scene as it is, and not on the scenes
/// that it saw while the content arrived (issue #892).
fn begins_anew(state: ProbeState, index: u32) -> bool {
    let since = ((state.flags >> 4u) - probe_grid.scene_epoch) & EPOCH_MASK;
    return any(state.cell != cell_of_probe(index)) || since > EPOCH_MASK / 2u;
}

/// How often a probe was measured, as far as that is still true.
fn valid_samples(state: ProbeState, index: u32) -> f32 {
    if begins_anew(state, index) {
        return 0.0;
    }
    if (state.flags >> 4u) != (probe_grid.epoch & EPOCH_MASK) {
        return min(state.samples, SAMPLES_AFTER_CHANGE);
    }
    return state.samples;
}

/// How often a probe was measured since the scene of the rays changed, before this frame. The
/// probes are measured in turn from `scene_first` on, so this does not depend on the frame in
/// which the scene changed, nor on changes of the light.
fn measurement(index: u32) -> u32 {
    let probes = u32(probe_grid.count.x * probe_grid.count.y * probe_grid.count.z);
    let order = (index + probes - probe_grid.scene_first % probes) % probes;
    if probe_grid.measured <= order {
        return 0u;
    }
    return (probe_grid.measured - order + probes - 1u) / probes;
}

/// A part of a whole turn, as an angle: the fraction of `step` 2^-32, in whole numbers, so
/// that it stays exact however large `measurement` is.
fn turn_angle(measurement: u32, step: u32) -> f32 {
    return f32((measurement * step) >> 8u) / 16777216.0 * 6.28318530718;
}

/// The turn of the rays of a probe in its measurement number `measurement`, another one for
/// each, spread evenly by irrational steps (Roberts 2018: 0.8191725, 0.6710436, 0.5497005).
/// It follows the measurements of the probe, not the frames, so that a probe measures the
/// same rays whenever it began.
fn ray_turn(measurement: u32) -> mat3x3<f32> {
    let a = turn_angle(measurement, 3518319097u);
    let b = turn_angle(measurement, 2882110316u);
    let c = turn_angle(measurement, 2360945670u);
    let x = mat3x3<f32>(1.0, 0.0, 0.0, 0.0, cos(a), sin(a), 0.0, -sin(a), cos(a));
    let y = mat3x3<f32>(cos(b), 0.0, -sin(b), 0.0, 1.0, 0.0, sin(b), 0.0, cos(b));
    let z = mat3x3<f32>(cos(c), sin(c), 0.0, -sin(c), cos(c), 0.0, 0.0, 0.0, 1.0);
    return x * y * z;
}

/// Direction of a ray, turned by `turn`. All directions are equally dense (spherical
/// Fibonacci).
fn ray_direction(ray: u32, turn: mat3x3<f32>) -> vec3<f32> {
    let around = 2.0 * 3.14159265359 * fract(f32(ray) * 0.61803398875);
    let z = 1.0 - (2.0 * f32(ray) + 1.0) / f32(probe_grid.rays);
    let flat = sqrt(clamp(1.0 - z * z, 0.0, 1.0));
    let direction = vec3<f32>(cos(around) * flat, sin(around) * flat, z);
    return normalize(turn * direction);
}
