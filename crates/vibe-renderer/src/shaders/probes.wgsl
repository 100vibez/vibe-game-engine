// Reading the light that probes have measured. Added to the end of every shader that
// needs it, together with probe_common.wgsl. That shader declares:
//
//   var<uniform> probe_grids: ProbeGrids;
//   var<storage, read> probe_states: array<ProbeState>;
//   var probe_light: texture_2d_array<f32>;
//   var probe_depth: texture_2d_array<f32>;
//
// Layer 0 of the pictures holds the probes being measured, layer 1 the copy that the picture
// passes from after the scene of the rays changed (ADR-0140), layer 2 of the light the two mixed,
// and layer 3 what was measured last, for the rays of the probes.
//   var probe_sampler: sampler;

// Whether the shader is the one of the rays of the probes (`gi/probes.rs`).
override PROBE_RAYS: bool = false;

/// Place of a direction in the picture of all probes. The direction is unfolded already.
fn probe_uv(index: u32, unfolded: vec2<f32>, size: f32, picture: vec2<f32>) -> vec2<f32> {
    let tile = vec2<f32>(f32(index % PROBE_COLUMNS), f32(index / PROBE_COLUMNS));
    let inside = (unfolded * 0.5 + 0.5) * (size - 2.0) + 1.0;
    return (tile * size + inside) / picture;
}

/// Light from around two directions, as averages that a matt surface with such a normal
/// would reflect.
struct ProbeLight {
    first: vec3<f32>,
    second: vec3<f32>,
    // How far the probes can be trusted, from 0 to 1.
    trust: f32,
}

/// How much a probe counts for a place, apart from how close it is (Majercik et al. 2019,
/// "Dynamic Diffuse Global Illumination with Ray-Traced Irradiance Fields", JCGT 8(2)).
/// `biased` is the place moved away from the surface.
fn probe_visibility(
    index: u32,
    layer: i32,
    probe: vec3<f32>,
    position: vec3<f32>,
    biased: vec3<f32>,
    normal: vec3<f32>,
    depth_size: vec2<f32>,
) -> f32 {
    // Probes behind the surface count little.
    let front = (dot(normalize(probe - position), normal) + 1.0) * 0.5;
    var weight = front * front + 0.2;

    // Probes that do not see the place hardly count (Chebyshev, as in variance shadow maps).
    let from_probe = biased - probe;
    let distance = length(from_probe);
    let direction = oct_encode(from_probe / max(distance, 1e-5));
    let uv = probe_uv(index, direction, PROBE_DEPTH_SIZE, depth_size);
    let seen = textureSampleLevel(probe_depth, probe_sampler, uv, layer, 0.0).xy;
    if distance > seen.x {
        let variance = abs(seen.x * seen.x - seen.y);
        let beyond = distance - seen.x;
        let visible = variance / (variance + beyond * beyond);
        weight *= visible * visible * visible;
    }

    // Make small weights smaller, without a step. Closeness is not part of this, so that a
    // close probe that does not see the place does not outweigh a farther one that does.
    weight = max(weight, 1e-6);
    if weight < 0.2 {
        weight *= weight * weight / 0.04;
    }
    return weight;
}

/// The probes that a place can read: those of the grid, or of a volume.
struct ProbeCage {
    // Place of the probe of cell 0.
    origin: vec3<f32>,
    spacing: f32,
    first_cell: vec3<i32>,
    count: vec3<i32>,
    // Index of the probe of the first cell in the buffers.
    first_probe: u32,
    // Whether its cells are wrapped into the buffers, as those of a grid that follows the
    // view. A place outside of a grid gets nothing from it; one outside of a volume gets
    // the probes of the volume's side.
    wraps: bool,
    // Where the states of its set begin in `probe_states`, and the layer of its pictures.
    states: u32,
    layer: i32,
}

/// The probes being measured, the copy that the picture passes from (ADR-0140), or the shown
/// ones.
struct ProbeSet {
    grid: ProbeGrid,
    // Where its states begin in `probe_states`, and its volumes in `volume_at`.
    states: u32,
    volumes: u32,
    // Its layer of the pictures.
    layer: i32,
}

/// The layer of the light that surfaces read (`probe_mix.wgsl`).
const SHOWN_LAYER: i32 = 2;
/// The layer of the light that was measured last (`probe_update.wgsl`).
const LAST_LAYER: i32 = 3;
/// Which light the rays of the probes read: that at rest, or behind it that of a layer.
var<private> rays_read: i32 = LAST_LAYER;

/// The probes being measured, and for a surface what is shown of them. That is mixed with the
/// copy while the picture passes from it and both have their probes at the same places.
fn probes_now() -> ProbeSet {
    if !PROBE_RAYS {
        return ProbeSet(probe_grids.now, 2u * probe_grids.old_states, 0u, SHOWN_LAYER);
    }
    return ProbeSet(probe_grids.now, 0u, 0u, 0);
}

fn probes_old() -> ProbeSet {
    return ProbeSet(probe_grids.old, probe_grids.old_states, MAX_PROBE_VOLUMES, 1);
}

fn grid_cage(which: ProbeSet) -> ProbeCage {
    return ProbeCage(vec3<f32>(0.0), which.grid.spacing, which.grid.first_cell, which.grid.count, 0u, true, which.states, which.layer);
}

fn volume_cage(volume: ProbeVolume, which: ProbeSet) -> ProbeCage {
    return ProbeCage(volume.origin, volume.spacing, vec3<i32>(0), volume.count, volume.first_probe, false, which.states, which.layer);
}

/// The light of the copy and of the probes being measured, mixed by the weight of the latter.
/// Where the copy gives nothing, the probes being measured count alone. The light and the
/// trust are mixed so that what a surface takes from them, `mix(sky, first, trust)`, is
/// mixed in the same way (ADR-0140).
fn mix_probe_light(old: ProbeLight, now: ProbeLight, weight: f32) -> ProbeLight {
    if old.trust <= 0.0 {
        return now;
    }
    let old_part = (1.0 - weight) * old.trust;
    let now_part = weight * now.trust;
    let trust = old_part + now_part;
    if trust <= 0.0 {
        return now;
    }
    let first = (old_part * old.first + now_part * now.first) / trust;
    let second = (old_part * old.second + now_part * now.second) / trust;
    return ProbeLight(first, second, trust);
}

/// `mix_probe_light` for sums of light times shares whose trusts are the sums of the shares,
/// as the volume light pass keeps them and as `probes_screen.wgsl` divides them by the trust.
/// The sums are weighted as they are, so that the division gives `mix_probe_light`.
fn mix_shared_probe_light(old: ProbeLight, now: ProbeLight, weight: f32) -> ProbeLight {
    if old.trust <= 0.0 {
        return now;
    }
    let keep = 1.0 - weight;
    let first = keep * old.first + weight * now.first;
    let second = keep * old.second + weight * now.second;
    return ProbeLight(first, second, keep * old.trust + weight * now.trust);
}

/// Whether the copy has to be read too: the picture passes from it, it is not mixed with the
/// probes being measured, and the shader is not the one of the rays, which read only the latter.
fn reads_old_probes() -> bool {
    return !PROBE_RAYS && probe_grids.weight < 1.0 && probe_grids.mixed == 0u;
}

/// The probe of a cell of a cage, and the cell that its state has to name.
fn probe_of_cell(cage: ProbeCage, cell: vec3<i32>, wrapped: vec3<i32>) -> u32 {
    let count = cage.count;
    if cage.wraps {
        return u32(wrapped.x + count.x * (wrapped.y + count.y * wrapped.z));
    }
    let local = cell - cage.first_cell;
    return cage.first_probe + u32(local.x + count.x * (local.y + count.y * local.z));
}

/// The cell of eight probes around a place.
struct CellAround {
    base: vec3<i32>,
    wrapped_base: vec3<i32>,
    between: vec3<f32>,
    /// Cells from the place to the nearest border of the cage.
    border: f32,
}

/// `place` is counted in cells of the cage.
fn cell_around(cage: ProbeCage, place: vec3<f32>) -> CellAround {
    let base = vec3<i32>(floor(place));
    let between = place - floor(place);
    let end = vec3<f32>(cage.count - 1);
    let inner = vec3<f32>(base - cage.first_cell) + between;
    let to_border = min(inner, end - inner);
    let border = min(to_border.x, min(to_border.y, to_border.z));
    // Cells keep their place in the buffers while the grid moves with the camera, so cells
    // are wrapped into the grid. The other corners are wrapped from the first one, which
    // takes no division.
    let count = cage.count;
    let wrapped_base = ((base % count) + count) % count;
    return CellAround(base, wrapped_base, between, border);
}

/// One of the eight probes around a place, and how much it counts there.
struct ProbeOfCorner {
    index: u32,
    weight: f32,
}

fn probe_of_corner(
    cage: ProbeCage,
    around: CellAround,
    position: vec3<f32>,
    biased: vec3<f32>,
    normal: vec3<f32>,
    i: i32,
    depth_size: vec2<f32>,
) -> ProbeOfCorner {
    let corner = vec3<i32>(i & 1, (i >> 1u) & 1, i >> 2u);
    let cell = around.base + corner;
    let wrapped = select(around.wrapped_base + corner, vec3<i32>(0), around.wrapped_base + corner >= cage.count);
    let index = probe_of_cell(cage, cell, wrapped);
    let state = probe_states[cage.states + index];
    let named = select(cell - cage.first_cell, cell, cage.wraps);
    // The rays of the probes take no light from a probe of an older scene until it is
    // measured again, so that the light of the new scene does not depend on the old one.
    // The screen keeps it until then, or it would turn dark (ADR-0140).
    let current = !PROBE_RAYS || !begins_anew(state, index);
    // A probe that is or was shown counts by its share, others when they were measured.
    let share = select(state.samples, 1.0, cage.layer == 0);
    let measured = cage.layer != 0 || state.samples >= 1.0;
    let used = measured && (state.flags & 1u) != 0u && all(state.cell == named) && current;
    let probe = cage.origin + (vec3<f32>(named) + state.offset) * cage.spacing;
    // Close probes count more (trilinear).
    let close = max(mix(1.0 - around.between, around.between, vec3<f32>(corner)), vec3<f32>(0.001));
    // The shown set has no depths of its own.
    let kept = i32((state.flags & READS_OLD_DEPTHS) / READS_OLD_DEPTHS);
    let depth_layer = select(cage.layer, kept, cage.layer == SHOWN_LAYER);
    let seen = probe_visibility(index, depth_layer, probe, position, biased, normal, depth_size);
    let weight = select(0.0, share * seen * close.x * close.y * close.z, used);
    return ProbeOfCorner(index, weight);
}

/// Light that arrives at a surface from around two directions, from the eight probes of one
/// cage around the place.
///
/// All eight probes around the place count, each by its closeness and by
/// `probe_visibility`, as in DDGI. Fewer are not enough: at the foot of a wall, the probes
/// on one side of the cell can all be inside the floor or behind the wall, and then the
/// light of what is behind it would come through.
fn light_in_cage(
    cage: ProbeCage,
    position: vec3<f32>,
    normal: vec3<f32>,
    to_viewer: vec3<f32>,
    first_place: vec2<f32>,
    second_place: vec2<f32>,
    both: bool,
) -> ProbeLight {
    let nothing = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    let dark = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 1.0);
    if probe_grids.dark == 2u {
        return dark;
    }
    // Depths are least certain right at a surface, so the point is moved away from it.
    let biased = position + (normal * 0.2 + to_viewer * 0.8) * 0.225 * cage.spacing;
    let end = vec3<f32>(cage.count - 1);
    var place = (biased - cage.origin) / cage.spacing;
    if !cage.wraps {
        // A place near the border of a volume, moved out of it, takes its outermost cell.
        let first = vec3<f32>(cage.first_cell);
        place = clamp(place, first, first + end - vec3<f32>(1e-3));
    }
    let around = cell_around(cage, place);
    let border = around.border;
    if cage.wraps && border <= 0.0 {
        return nothing;
    }

    let light_size = vec2<f32>(textureDimensions(probe_light));
    let light_layer = select(cage.layer, rays_read, PROBE_RAYS);
    let depth_size = vec2<f32>(textureDimensions(probe_depth));
    var first_sum = vec3<f32>(0.0);
    var second_sum = vec3<f32>(0.0);
    var weights = 0.0;
    // Without a branch around a probe that is not used: it gets no weight, and the reads
    // of all eight probes can wait for memory together.
    for (var i = 0; i < 8; i = i + 1) {
        let near = probe_of_corner(cage, around, position, biased, normal, i, depth_size);
        let index = near.index;
        let weight = near.weight;
        let first_uv = probe_uv(index, first_place, PROBE_LIGHT_SIZE, light_size);
        first_sum += weight * textureSampleLevel(probe_light, probe_sampler, first_uv, light_layer, 0.0).rgb;
        if both {
            let second_uv = probe_uv(index, second_place, PROBE_LIGHT_SIZE, light_size);
            second_sum += weight * textureSampleLevel(probe_light, probe_sampler, second_uv, light_layer, 0.0).rgb;
        }
        weights += weight;
    }
    if weights <= 0.0 {
        if probe_grids.dark != 0u {
            return dark;
        }
        return nothing;
    }
    // The probes keep their light without the exposure of the camera.
    let exposed = PROBE_LIGHT_UNIT * probe_grids.exposure;
    let first_light = first_sum / weights * exposed;
    let second_light = select(first_light, second_sum / weights * exposed, both);
    let trust = select(1.0, clamp(border * 2.0, 0.0, 1.0), cage.wraps);
    return ProbeLight(first_light, second_light, trust);
}
