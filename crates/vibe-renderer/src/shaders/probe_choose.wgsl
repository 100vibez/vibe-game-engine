// Chooses the probes that a frame measures: those that were not measured often enough yet, in turn
// (ADR-0213). Added to it: probe_turns.wgsl, probe_common.wgsl and what that needs.
//
// The probes are looked at in blocks. `count_due` counts those that are due in each block, `choose`
// takes as many whole blocks as the frame has room for, and `list_due` writes their probes down.

@group(0) @binding(0) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(1) var<storage, read_write> probe_states: array<ProbeState>;
@group(0) @binding(2) var<storage, read_write> rays: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read> probe_tables: ProbeTables;

// In place of the first slot of a block that this frame does not measure.
const NOT_NOW: f32 = -1.0;

// Which probes of the block of a workgroup are due.
var<workgroup> due: array<u32, BLOCK>;

/// Whether a probe still has to be measured. One that rests knows its light well enough, and one
/// that began anew, or whose light changed, does not.
fn is_due(index: u32) -> bool {
    return valid_samples(probe_states[index], index) < probe_grids.rounds;
}

fn look(block: u32, local: u32) {
    let order = block * BLOCK + local;
    due[local] = 0u;
    if order < measured_probes() {
        due[local] = select(0u, 1u, is_due(probe_in_order(order)));
    }
}

@compute @workgroup_size(64)
fn count_due(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) local: u32) {
    look(group.x, local);
    workgroupBarrier();
    if local == 0u {
        var sum = 0u;
        for (var i = 0u; i < BLOCK; i = i + 1u) {
            sum += due[i];
        }
        rays[BLOCKS_AT + group.x] = vec4<f32>(f32(sum), 0.0, 0.0, 0.0);
    }
}

@compute @workgroup_size(1)
fn choose() {
    let blocks = (measured_probes() + BLOCK - 1u) / BLOCK;
    let next = turns_at(probe_grids.old_states);
    var first = probe_states[next].flags;
    if probe_grids.now.measured == 0u {
        // The scene begins anew, from the probe that the program says.
        first = probe_grids.now.scene_first / BLOCK;
    }
    first = select(first, 0u, first >= blocks);
    var count = 0u;
    var taken = 0u;
    for (; taken < blocks; taken = taken + 1u) {
        let row = BLOCKS_AT + (first + taken) % blocks;
        let more = u32(rays[row].x);
        if count + more > probe_grids.now.update_count {
            break;
        }
        rays[row].x = f32(count);
        count += more;
    }
    for (var i = taken; i < blocks; i = i + 1u) {
        rays[BLOCKS_AT + (first + i) % blocks].x = NOT_NOW;
    }
    rays[0].x = f32(count);
    probe_states[next].flags = (first + taken) % max(blocks, 1u);
}

@compute @workgroup_size(64)
fn list_due(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) local: u32) {
    look(group.x, local);
    workgroupBarrier();
    let first = rays[BLOCKS_AT + group.x].x;
    if local != 0u || first == NOT_NOW {
        return;
    }
    var row = LIST_AT + u32(first);
    for (var i = 0u; i < BLOCK; i = i + 1u) {
        if due[i] != 0u {
            rays[row] = vec4<f32>(f32(probe_in_order(group.x * BLOCK + i)), 0.0, 0.0, 0.0);
            row += 1u;
        }
    }
}
