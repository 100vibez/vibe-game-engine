// Mixes the copy of older probes with the probes being measured, while the picture passes from
// the one to the other (ADR-0140), so that surfaces read one set of probes (issue #1324).
//
// Only the light is mixed. What a probe sees, and where it stands, is read from one set: as it is
// measured now, or from the copy while the probe is of no use yet. With depths mixed from both, a
// probe behind an object that arrived seems to see half through it, and its light comes out as a
// bright patch on the dark side.

@group(0) @binding(0) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(1) var<storage, read_write> probe_states: array<ProbeState>;
// Layer 0 for the probes being measured, layer 1 for the copy.
@group(0) @binding(2) var light_sets: texture_2d_array<f32>;
@group(0) @binding(3) var light_picture: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var<storage, read> probe_volumes: array<ProbeVolume>;

/// How much a probe counts in the picture, and the part of it that is newly measured.
struct Shares {
    whole: f32,
    new_part: f32,
}

fn of_use(state: ProbeState, cell: vec3<i32>) -> bool {
    return state.samples >= 1.0 && (state.flags & 1u) != 0u && all(state.cell == cell);
}

/// The shares of a probe: each set counts by its weight, if the probe is of use in it.
fn shares_of(index: u32) -> Shares {
    let cell = probe_place(index).cell;
    let old = select(0.0, 1.0 - probe_grids.weight, of_use(probe_states[probe_grids.old_states + index], cell));
    let now = select(0.0, probe_grids.weight, of_use(probe_states[index], cell));
    let whole = old + now;
    if whole <= 0.0 {
        return Shares(0.0, 1.0);
    }
    return Shares(whole, now / whole);
}

var<workgroup> new_part: f32;

@compute @workgroup_size(8, 8)
fn mix_light(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) inside: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
) {
    let index = probe_in_order(group.x);
    if local == 0u {
        new_part = shares_of(index).new_part;
    }
    let part = workgroupUniformLoad(&new_part);
    let tile = vec2<u32>(index % PROBE_COLUMNS, index / PROBE_COLUMNS);
    let pixel = tile * u32(PROBE_LIGHT_SIZE) + inside.xy;
    let now = textureLoad(light_sets, pixel, 0, 0);
    let old = textureLoad(light_sets, pixel, 1, 0);
    textureStore(light_picture, pixel, mix(old, now, part));
}

/// The states of the mixed set. `samples` holds how much a probe counts, from 0 to 1, and a flag
/// says whose depths it has.
@compute @workgroup_size(64)
fn mix_states(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= measured_probes() {
        return;
    }
    let index = probe_in_order(id.x);
    let shares = shares_of(index);
    let old = probe_states[probe_grids.old_states + index];
    let now = probe_states[index];
    let cell = probe_place(index).cell;
    let keeps_old = of_use(old, cell) && !of_use(now, cell);
    let offset = select(now.offset, old.offset, keeps_old);
    let flags = select(0u, 1u, shares.whole > 0.0) | select(0u, READS_OLD_DEPTHS, keeps_old);
    probe_states[2u * probe_grids.old_states + index] = ProbeState(offset, shares.whole, cell, flags);
}
