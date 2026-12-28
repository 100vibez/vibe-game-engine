// Adds layers of changed light to each other and to the light at rest, before a frame measures
// (ADR-0213). Added to it: probe_layer_memory.wgsl, probe_turns.wgsl, probe_common.wgsl and what
// that needs.

@group(0) @binding(0) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(1) var<storage, read_write> probe_states: array<ProbeState>;
@group(0) @binding(2) var<storage, read_write> light_memory: array<LightMemory>;
@group(0) @binding(3) var<storage, read_write> layer_memory: array<LayerPixel>;
@group(0) @binding(4) var last_light: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(5) var<storage, read> probe_tables: ProbeTables;
// Only for `probe_turns.wgsl`.
@group(0) @binding(6) var<storage, read> rays: array<vec4<f32>>;

// As in `probe_update.wgsl`.
struct LightMemory {
    light: vec3<f32>,
    before: u32,
}

// The kinds of steps (`Step`, `gi/layers.rs`).
const ADD: u32 = 1u;
const FOLD: u32 = 2u;
const BEGIN_AGAIN: u32 = 3u;
const RENEW: u32 = 4u;

/// The part of its light that a probe has to change by to be measured once more. Elsewhere the noise
/// of a layer is small, and new measurements would only put other noise in the place of the old.
const NOTICEABLE: f32 = 0.1;
/// A probe that keeps less than this part of its light knows mostly the noise of what went.
const NEARLY_ALL: f32 = 0.05;

// The light at rest of a probe before the layers went into it, after it, and what they changed.
var<workgroup> was: atomic<u32>;
var<workgroup> stays: atomic<u32>;
var<workgroup> differs: atomic<u32>;

/// Light as a whole number, of which the 64 pixels of a probe can be added up.
fn counted(light: vec3<f32>) -> u32 {
    return u32(clamp(dot(light, vec3<f32>(1.0)) * 4096.0, 0.0, 6e7));
}

/// Lets a probe go on as if it was measured `times` times, with the rays of a fresh start then.
fn measure_from(index: u32, times: f32) {
    let samples = min(probe_states[index].samples, times);
    probe_states[index].samples = samples;
    probe_states[turns_at(index)].flags = u32(samples);
}

/// Decides what a probe measures after layers went into its light at rest. One that lost nearly
/// all of its light measures at once, as after a change of the light. One that changed noticeably
/// waits until nothing changes any longer: new measurements bring other noise, which is seen
/// beside a change.
fn after_fold(index: u32) {
    let before = f32(atomicLoad(&was));
    if f32(atomicLoad(&differs)) < NOTICEABLE * before {
        return;
    }
    if f32(atomicLoad(&stays)) < NEARLY_ALL * before {
        measure_from(index, SAMPLES_AFTER_CHANGE);
    } else {
        probe_states[turns_at(index)].flags |= RENEWAL_DUE;
    }
}

/// Takes the light out of a layer, whose rays then find none.
fn take(layer: u32, place: u32, pixel: vec2<u32>) -> LayerLight {
    let light = layer_light(in_layer(layer, place));
    keep_layer_light(in_layer(layer, place), LayerLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0));
    textureStore(last_light, pixel, 1u + layer, vec4<f32>(0.0, 0.0, 0.0, 1.0));
    return light;
}

fn add_to_layer(step: vec4<u32>, place: u32, pixel: vec2<u32>) {
    let light = take(step.y, place, pixel);
    let to = in_layer(step.z, place);
    var sum = layer_light(to);
    sum.average += light.average;
    sum.last += light.last;
    sum.times = select(light.times, min(light.times, sum.times), step.w != 0u);
    keep_layer_light(to, sum);
    textureStore(last_light, pixel, 1u + step.z, vec4<f32>(sum.last, 1.0));
}

fn fold(layer: u32, place: u32, pixel: vec2<u32>) {
    let change = take(layer, place, pixel).average;
    let old = light_memory[place].light;
    let light = max(old + change, vec3<f32>(0.0));
    atomicAdd(&was, counted(old));
    atomicAdd(&stays, counted(light));
    atomicAdd(&differs, counted(abs(change)));
    light_memory[place].light = light;
    textureStore(last_light, pixel, 0u, vec4<f32>(min(light, vec3<f32>(65504.0)), 1.0));
}

@compute @workgroup_size(8, 8)
fn merge(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
    @builtin(local_invocation_index) number: u32,
) {
    let index = group.x;
    let place = index * 64u + number;
    let pixel = vec2<u32>(index % PROBE_COLUMNS, index / PROBE_COLUMNS) * 8u + local.xy;
    var renews = false;
    for (var i = 0u; i < 12u; i = i + 1u) {
        let step = probe_grids.steps[i];
        if step.x == ADD {
            add_to_layer(step, place, pixel);
        } else if step.x == FOLD {
            fold(step.y, place, pixel);
        } else if step.x == BEGIN_AGAIN {
            var light = layer_light(in_layer(step.y, place));
            light.times = 0.0;
            keep_layer_light(in_layer(step.y, place), light);
        } else if step.x == RENEW {
            renews = true;
        }
    }
    workgroupBarrier();
    if number != 0u {
        return;
    }
    if atomicLoad(&differs) > 0u {
        after_fold(index);
    }
    // What it knows is right but for noise, and gives way evenly to new measurements.
    if renews && (probe_states[turns_at(index)].flags & RENEWAL_DUE) != 0u {
        measure_from(index, probe_grids.arrived);
    }
}
