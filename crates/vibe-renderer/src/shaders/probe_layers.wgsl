// TRIAL 3 of #1580, local only: chooses the probes of a frame, and lets layers go into others.
@group(0) @binding(0) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(1) var<storage, read_write> probe_states: array<ProbeState>;
@group(0) @binding(2) var<storage, read> probe_tables: ProbeTables;
@group(0) @binding(3) var<storage, read_write> work: Work;
@group(0) @binding(4) var<storage, read_write> light_memory: array<LightMemory>;
@group(0) @binding(5) var<storage, read_write> layer_memory: array<LayerPixel>;
@group(0) @binding(6) var last_light: texture_storage_2d_array<rgba16float, write>;

struct LightMemory { light: vec3<f32>, before: u32, }

fn is_due(index: u32, epoch: u32) -> bool {
    let state = probe_states[index];
    let layers = probe_grids.active_layers;
    let samples = valid_samples(state, index);
    if samples < 1.0 { return true; }
    let rests = samples >= probe_grids.rest_total;
    if rests && layers == 0u { return false; }
    let know = work.probes[index];
    let every = select(1u, probe_grids.grid_every, index < VOLUME_PROBES_FROM && surface_probes() > 0u);
    // One that the change hardly reaches waits longer.
    let far = select(1u, 4u, probe_grids.need > 0u && rests && bitcast<f32>(know.z) < 0.01);
    // A change that it has not seen yet comes first.
    if layers != 0u && know.w != probe_grids.change { return true; }
    return (index + epoch) % (every * far) == 0u;
}

// Probes are chosen in blocks of 64, in turn, as many whole blocks as there is room for.
const NOT_NOW: u32 = 0xffffffffu;
var<workgroup> due: array<u32, 64>;

fn epoch_of(block: u32) -> u32 {
    return work.epoch + select(0u, 1u, block < work.cursor);
}

fn look(block: u32, local: u32) {
    let order = block * 64u + local;
    due[local] = 0u;
    if order < measured_probes() {
        due[local] = select(0u, 1u, is_due(probe_in_order(order), epoch_of(block)));
    }
}

@compute @workgroup_size(64)
fn count_due(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) local: u32) {
    look(group.x, local);
    workgroupBarrier();
    if local == 0u {
        var sum = 0u;
        for (var i = 0u; i < 64u; i = i + 1u) { sum += due[i]; }
        work.blocks[group.x] = sum;
    }
}

@compute @workgroup_size(1)
fn choose() {
    let blocks = (measured_probes() + 63u) / 64u;
    var count = 0u;
    var taken = 0u;
    let first = select(work.cursor, 0u, work.cursor >= blocks);
    for (; taken < blocks; taken = taken + 1u) {
        let block = (first + taken) % blocks;
        let more = work.blocks[block];
        if count + more > probe_grids.now.update_count { break; }
        work.blocks[block] = count;
        count += more;
    }
    for (var i = taken; i < blocks; i = i + 1u) { work.blocks[(first + i) % blocks] = NOT_NOW; }
    work.count = count;
    let next = first + taken;
    work.next_cursor = next % max(blocks, 1u);
    work.next_epoch = work.epoch + select(0u, 1u, next >= blocks);
}

@compute @workgroup_size(64)
fn list_due(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) local: u32) {
    look(group.x, local);
    workgroupBarrier();
    let first = work.blocks[group.x];
    if local == 0u && first != NOT_NOW {
        var at = first;
        for (var i = 0u; i < 64u; i = i + 1u) {
            if due[i] != 0u {
                work.list[at] = probe_in_order(group.x * 64u + i);
                at += 1u;
            }
        }
    }
}

// The light at rest of a probe before and after layers went into it, and what they changed.
var<workgroup> was: atomic<u32>;
var<workgroup> stays: atomic<u32>;
var<workgroup> differs: atomic<u32>;

fn counted_light(light: vec3<f32>) -> u32 {
    return u32(clamp(dot(light, vec3<f32>(1.0)) * 4096.0, 0.0, 6e7));
}

/// The part of the light of a probe that has to change for it to be renewed. Elsewhere the noise of
/// a layer is small, and new measurements would only put other noise in the place of the old.
const RENEWED_FROM: f32 = 0.1;

/// Decides what a probe measures after layers went into its light at rest.
///
/// One that lost nearly all its light knows mostly the noise of what went, so it measures at once as
/// after a change of the light. One that changed noticeably is to be renewed once nothing changes
/// any more (`renew_now`): new measurements bring other noise, which is seen beside a change.
fn renew(index: u32) {
    let before = f32(atomicLoad(&was));
    if f32(atomicLoad(&differs)) < RENEWED_FROM * before { return; }
    let lost = f32(atomicLoad(&stays)) < 0.05 * before;
    if lost {
        measure_from(index, 4.0);
    } else {
        work.probes[index].x |= RENEWAL_DUE;
    }
}

/// Lets a probe go on as if it was measured so often, with the rays of a fresh start at that time.
fn measure_from(index: u32, times: f32) {
    let samples = min(probe_states[index].samples, times);
    probe_states[index].samples = samples;
    work.probes[index].x = u32(samples);
}

@compute @workgroup_size(8, 8)
fn merge(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_id) pixel: vec3<u32>) {
    let index = group.x;
    let place = index * 64u + pixel.y * 8u + pixel.x;
    let to = vec2<u32>(index % PROBE_COLUMNS, index / PROBE_COLUMNS) * 8u + pixel.xy;
    var renew_now = false;
    for (var i = 0u; i < probe_grids.op_count; i = i + 1u) {
        let op = probe_grids.ops[i];
        if op.x == 4u {
            renew_now = true;
            continue;
        }
        if op.x == 3u {
            layer_memory[op.y * probe_grids.old_states * 64u + place].average.a = 0.0;
            continue;
        }
        let source_layer = layer_memory[op.y * probe_grids.old_states * 64u + place];
        layer_memory[op.y * probe_grids.old_states * 64u + place] = LayerPixel(vec4<f32>(0.0), vec4<f32>(0.0));
        textureStore(last_light, to, 1u + op.y, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        if op.x == 2u {
            let old = light_memory[place].light;
            let light = old + source_layer.average.rgb;
            atomicAdd(&was, counted_light(old));
            atomicAdd(&stays, counted_light(light));
            atomicAdd(&differs, counted_light(abs(source_layer.average.rgb)));
            light_memory[place].light = light;
            textureStore(last_light, to, 0u, vec4<f32>(clamp(light, vec3<f32>(0.0), vec3<f32>(65504.0)), 1.0));
            continue;
        }
        let into = op.z * probe_grids.old_states * 64u + place;
        var target_layer = layer_memory[into];
        let samples = select(source_layer.average.a, min(source_layer.average.a, target_layer.average.a), op.w != 0u);
        target_layer.average = vec4<f32>(target_layer.average.rgb + source_layer.average.rgb, samples);
        target_layer.last = vec4<f32>(target_layer.last.rgb + source_layer.last.rgb, 1.0);
        layer_memory[into] = target_layer;
        textureStore(last_light, to, 1u + op.z, vec4<f32>(target_layer.last.rgb, 1.0));
    }
    workgroupBarrier();
    if any(pixel.xy != vec2<u32>(0u)) { return; }
    if atomicLoad(&differs) > 0u { renew(index); }
    // What it knows gives way evenly to new measurements.
    if renew_now && (work.probes[index].x & RENEWAL_DUE) != 0u { measure_from(index, probe_grids.arrived); }
}
