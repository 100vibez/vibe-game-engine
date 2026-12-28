// What all shaders with probes have in common. They declare
// `var<uniform> probe_grids: ProbeGrids`. The volumes, in the order in which they are read
// (ADR-0119), and the probes at surfaces (ADR-0191) come from `volume_at`, `surface_probes`,
// `surface_place` and `surface_in_order`, of probe_tables.wgsl with probe_volume_list.wgsl, or of
// probes_grid.wgsl for a shader that reads neither. The volumes are not part of the uniform: read
// from a uniform with an index that changes, they cost a surface far more than from a storage
// buffer.

struct ProbeGrid {
    // Cell of the first probe, in units of the spacing.
    first_cell: vec3<i32>,
    // Distance between probes, in world units.
    spacing: f32,
    count: vec3<i32>,
    // The number of the scene of the rays, never 0. A probe measured in another scene begins
    // anew.
    scene: u32,
    // The first probe of the turn as the program counts it, and how many are measured in this
    // frame at most. `probe_choose.wgsl` says which.
    first_probe: u32,
    update_count: u32,
    rays: u32,
    // Goes up when the light or the scene changes.
    light: u32,
    // 0 in the frame in which the scene of the rays changed, and the first probe measured after
    // the change.
    measured: u32,
    scene_first: u32,
    // Probes of the volumes, which come before those of the grid in the order of measuring,
    // and the number of volumes.
    volume_probes: u32,
    volume_count: u32,
}

// The grid of the probes being measured, and the grid of the copy that the picture passes
// from when the scene of the rays changed (ADR-0140). The copy's states follow the measured
// ones in `probe_states`, its volumes follow theirs in `volume_at`, and its light and
// depths are layer 1 of the pictures.
struct ProbeGrids {
    now: ProbeGrid,
    old: ProbeGrid,
    // How much the probes being measured count; 1 when the picture does not pass from the
    // copy, which is then not read.
    weight: f32,
    // Index of the copy's first state in `probe_states`.
    old_states: u32,
    // The factor of the exposure of the camera, by which the light of this frame was
    // multiplied. The probes keep their light without it, so that what they measured stays
    // right when the exposure changes (ADR-0140).
    exposure: f32,
    // After the probes of another scene were forgotten, a place without a probe of use is
    // dark: lit by the sky, a closed room would flash (ADR-0140). 2 while there is no grid of
    // this scene yet, and every place is dark; 1 until its probes have been measured, for the
    // places that they cover; 0 otherwise.
    dark: u32,
    // 1 when surfaces read the shown set (`probe_mix.wgsl`): its states follow the copy's, and its
    // light is layer 2 of the picture. 0 when the probes of the copy and those being measured do
    // not stand at the same places, and surfaces read them apart.
    mixed: u32,
    // 1 while nobody sees the picture, or when the scene asks for no steps: the shown set is
    // then what was measured, at once.
    at_once: u32,
    // The most that the shown set may change in this frame (`gi/even.rs`): its light, in a
    // picture whose values go from 0 to 1 and that has no tone curve, and the share of a probe.
    light_step: f32,
    share_step: f32,
    // What the picture is multiplied by after the probes were read, without the automatic
    // exposure, and its contrast (`as_seen`, `probe_mix.wgsl`).
    picture: f32,
    contrast: f32,
    // How often a probe counts as measured when what it measures has arrived (`averaged`,
    // `probe_update.wgsl`), and in how many measurements after that the average until then gives way
    // to a new one.
    arrived: f32,
    passage: f32,
    // How often a probe is measured before it rests.
    rounds: f32,
    // A bit for each layer of changed light that is measured (`gi/layers.rs`).
    active_layers: u32,
    // Another number after each change that came into a layer.
    change: u32,
    // How seldom a probe of the grid has its turn while layers are measured.
    grid_every: u32,
    // The first box of the older scene of the rays, whose light the light at rest is. 0 when the
    // light at rest is that of the scene as it is.
    older_scene: u32,
    // Another number after each scene of the rays that is measured as a change, 0 without one.
    scene_change: u32,
    // Which lights of the list are at rest, and which each layer has: the first, how many, and how
    // many suns, which come first. The last ones are those at rest and of layer 0 together, while
    // there is an older scene.
    lights_of: array<vec4<u32>, 7>,
    // What is done with the layers before the frame measures (`merge`, `probe_layers.wgsl`).
    steps: array<vec4<u32>, 12>,
}

// A box in which probes lie closer together than in the grid (ADR-0119).
struct ProbeVolume {
    // Place of the probe of cell 0, in world units.
    origin: vec3<f32>,
    spacing: f32,
    count: vec3<i32>,
    // Index of its first probe in the buffers.
    first_probe: u32,
    // The box in which it counts fully.
    low: vec3<f32>,
    high: vec3<f32>,
}

// Where a probe stands, in the grid, in a volume or at a surface.
struct ProbePlace {
    // Place of the probe of cell 0: of the world for the grid, of its volume for a volume.
    origin: vec3<f32>,
    spacing: f32,
    // The cell that it stands for: in the world for the grid, in its volume for a volume.
    cell: vec3<i32>,
    // What its state names it: the cell, and for a probe at a surface its level too.
    name: vec3<i32>,
}

struct ProbeState {
    // Place in its cell, in units of the spacing.
    offset: vec3<f32>,
    // How often it was measured.
    samples: f32,
    // The name of the place that it was measured for (`ProbePlace`).
    cell: vec3<i32>,
    // Bit 0: it is of use. Bits 1 to 3: how often it was moved. Bits 4 to 8: the number of the
    // light, and bits 9 to 23: that of the scene (`stamp_of_now`). The rest: how often its
    // distances were measured, at most 255.
    flags: u32,
}

// Rays of a probe in one frame that look at glowing bodies. Each has two rows after those of
// the other rays: its light and its direction.
const GLOW_RAYS: u32 = 8u;

// Pixels of a probe, with one on each side that repeats the opposite edge.
const PROBE_LIGHT_SIZE: f32 = 8.0;
const PROBE_DEPTH_SIZE: f32 = 16.0;
const PROBE_COLUMNS: u32 = 64u;
// The distance of the back of a face that a probe lies on, as a ray stores it.
const TOUCHING: f32 = 1e-6;
// The bits of the light and of the scene in the flags of a probe.
const LIGHT_MASK: u32 = 0x1fu;
const SCENE_MASK: u32 = 0x7fffu;
// The flag of a probe of the mixed set that is read with the depths of the copy.
const READS_OLD_DEPTHS: u32 = 2u;
// Volumes that are read at once (`MAX_VOLUMES`, `gi/volumes.rs`).
const MAX_PROBE_VOLUMES: u32 = 8u;
// Index of the first probe of the volumes in the buffers: after all probes that a grid can
// have (`MAX_PROBES`, `gi/grid.rs`).
const VOLUME_PROBES_FROM: u32 = 4096u;
// The luminance that a stored value of 1 stands for, in cd/m². With it, the 16-bit floats
// reach a million cd/m², far above a white wall in the sun (30,000).
const PROBE_LIGHT_UNIT: f32 = 16.0;

// How often a probe counts as measured after the light changed. It goes on from what it
// knew, but follows the new light quickly.
const SAMPLES_AFTER_CHANGE: f32 = 4.0;

/// The cell that a probe of the grid stands for, while the grid is where it is. Cells keep
/// their place in the buffers while the grid moves with the camera.
fn cell_of_probe(index: u32) -> vec3<i32> {
    let count = probe_grids.now.count;
    let i = i32(index);
    let wrapped = vec3<i32>(i % count.x, (i / count.x) % count.y, i / (count.x * count.y));
    let first = probe_grids.now.first_cell;
    return first + (((wrapped - first) % count) + count) % count;
}

/// Where a probe stands: in the grid, in the volume whose probes it is one of, or at a surface.
/// The probes at surfaces have the numbers after those of the volumes.
fn probe_place(index: u32) -> ProbePlace {
    if index < VOLUME_PROBES_FROM {
        let cell = cell_of_probe(index);
        return ProbePlace(vec3<f32>(0.0), probe_grids.now.spacing, cell, cell);
    }
    let slot = index - VOLUME_PROBES_FROM;
    if surface_probes() > 0u && slot >= probe_grids.now.volume_probes {
        return surface_place(slot);
    }
    for (var v = 0u; v < min(probe_grids.now.volume_count, MAX_PROBE_VOLUMES); v = v + 1u) {
        let volume = volume_at(v);
        let count = volume.count;
        let i = i32(index) - i32(volume.first_probe);
        if i >= 0 && i < count.x * count.y * count.z {
            let cell = vec3<i32>(i % count.x, (i / count.x) % count.y, i / (count.x * count.y));
            return ProbePlace(volume.origin, volume.spacing, cell, cell);
        }
    }
    return ProbePlace(vec3<f32>(0.0), probe_grids.now.spacing, vec3<i32>(-1), vec3<i32>(-1));
}

/// Where a probe is, moved by `offset` cells from the middle of its cell.
fn probe_position(place: ProbePlace, offset: vec3<f32>) -> vec3<f32> {
    return place.origin + (vec3<f32>(place.cell) + offset) * place.spacing;
}

/// All probes that are measured: those of the volumes, those at surfaces and those of the grid.
fn measured_probes() -> u32 {
    let count = probe_grids.now.count;
    return u32(count.x * count.y * count.z) + probe_grids.now.volume_probes + surface_probes();
}

/// The probe at a place in the order of measuring: first those of the volumes, then those at
/// surfaces, then those of the grid.
fn probe_in_order(order: u32) -> u32 {
    if order < probe_grids.now.volume_probes {
        return VOLUME_PROBES_FROM + order;
    }
    let after = order - probe_grids.now.volume_probes;
    if after < surface_probes() {
        return VOLUME_PROBES_FROM + surface_in_order(after);
    }
    return after - surface_probes();
}

/// How much a volume counts at a place: fully inside its box, and less over one of its cells
/// outside, on each axis (Majercik et al. 2021, section 7.3).
fn probe_volume_weight(volume: ProbeVolume, position: vec3<f32>) -> f32 {
    let outside = max(max(volume.low - position, position - volume.high), vec3<f32>(0.0));
    let each = clamp(1.0 - outside / volume.spacing, vec3<f32>(0.0), vec3<f32>(1.0));
    return each.x * each.y * each.z;
}

/// The bits of a probe's flags that say for which scene and which light it was measured. They are
/// only compared for equality: every probe is measured again long before the same numbers come
/// back, however often the light changes.
fn stamp_of_now() -> u32 {
    return (probe_grids.now.scene << 9u) | ((probe_grids.now.light & LIGHT_MASK) << 4u);
}

/// Whether a probe begins anew in this measurement: it was measured for another cell, or
/// in another scene of the rays, or never. It then forgets its place, its light and
/// its depths, so that what it measures depends on the scene as it is, and not on the scenes
/// that it saw while the content arrived (issue #892).
fn begins_anew(state: ProbeState, index: u32) -> bool {
    let scene = (state.flags >> 9u) & SCENE_MASK;
    return any(state.cell != probe_place(index).name) || scene != probe_grids.now.scene;
}

/// How often a probe was measured, as far as that is still true.
fn valid_samples(state: ProbeState, index: u32) -> f32 {
    if begins_anew(state, index) {
        return 0.0;
    }
    if ((state.flags >> 4u) & LIGHT_MASK) != (probe_grids.now.light & LIGHT_MASK) {
        return min(state.samples, SAMPLES_AFTER_CHANGE);
    }
    return state.samples;
}

/// How often the distances around a probe were measured from where it stands. A change of the
/// light does not change them: measured quickly again, they would only be less exact, and the
/// probe would seem to see a place in one frame and not in the next.
fn valid_distances(state: ProbeState, index: u32) -> f32 {
    return select(f32(state.flags >> 24u), 0.0, begins_anew(state, index));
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
    let z = 1.0 - (2.0 * f32(ray) + 1.0) / f32(probe_grids.now.rays);
    let flat = sqrt(clamp(1.0 - z * z, 0.0, 1.0));
    let direction = vec3<f32>(cos(around) * flat, sin(around) * flat, z);
    return normalize(turn * direction);
}
