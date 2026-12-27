// Adds what the rays found to the probes. `probe_common.wgsl` is added to the end.

const FAR: f32 = 1e20;
const LIGHT_PIXELS: u32 = 8u;
const DEPTH_PIXELS: u32 = 16u;
// How often a probe may be moved out of a wall.
const MAX_MOVES: u32 = 5u;
// Part of the spacing that a probe may be moved.
const MAX_OFFSET: f32 = 0.45;

@group(0) @binding(0) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(1) var<storage, read_write> probe_states: array<ProbeState>;
@group(0) @binding(2) var<storage, read> rays: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> light_memory: array<LightMemory>;
@group(0) @binding(4) var<storage, read_write> depth_memory: array<vec2<f32>>;
@group(0) @binding(5) var light_picture: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var depth_picture: texture_storage_2d<rgba16float, write>;
@group(0) @binding(7) var<storage, read> probe_tables: ProbeTables;
@group(0) @binding(8) var last_light: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(9) var<storage, read_write> layer_memory: array<LayerPixel>;
@group(0) @binding(10) var<storage, read_write> work: Work;

// What a pixel of a probe keeps: the average of its light, and that of the measurements until what
// they find had arrived, `packed`.
struct LightMemory {
    light: vec3<f32>,
    before: u32,
}

// Rays of a probe at most, as `RAYS_PER_PROBE` in `gi/grid.rs`.
const MOST_RAYS: u32 = 96u;

// The rays of the probe of a workgroup: their directions, and what they found. All pixels of the
// probe read them.
var<workgroup> directions: array<vec3<f32>, MOST_RAYS>;
var<workgroup> found: array<vec4<f32>, MOST_RAYS>;
var<workgroup> changed: array<vec3<f32>, 480>;

fn probe_in_slot(slot: u32) -> u32 {
    return work.list[min(slot, 1023u)];
}

/// Part that the new measurement of the light has. Later ones count more than early ones, which
/// did not yet know the light that bounces, or still knew that of a lamp that is off.
fn new_light_part(samples: f32) -> f32 {
    return select(4.0 / (samples + 8.0), 1.0, samples < 1.0);
}

/// The average of a pixel with a new measurement of its light. Once the measurements have
/// arrived at the light as it is now, the average until then is kept apart and gives way evenly to
/// that of the measurements since. Nothing of the light before is left then: of light that was a
/// thousand times brighter than white, a little would stay in the picture for good. No single
/// measurement counts much, however few rays found the light (issue #1427).
///
/// Each probe has to come by `late == 0` exactly once after a change of the light. So `arrived` may
/// only change together with the number of the light (`Schedule::set_rounds`).
fn averaged(memory: LightMemory, samples: f32, measured: vec3<f32>) -> LightMemory {
    let late = samples - probe_grids.arrived;
    if late < 0.0 {
        let part = new_light_part(samples);
        // Not a mix at the first measurement: what was there may not even be a number.
        return LightMemory(select(mix(memory.light, measured, part), measured, part >= 1.0), 0u);
    }
    if late >= probe_grids.passage {
        return LightMemory(mix(memory.light, measured, 1.0 / (late + 1.0)), memory.before);
    }
    var light = memory.light;
    var before = memory.before;
    if late < 1.0 {
        before = packed(light);
        // As it is taken away again, without what the packing rounded.
        light = unpacked(before);
    }
    light += (measured - unpacked(before)) / probe_grids.passage;
    return LightMemory(max(light, vec3<f32>(0.0)), before);
}

/// Three numbers with 9 bits each and one exponent for all.
fn packed(light: vec3<f32>) -> u32 {
    let most = min(max(light.r, max(light.g, light.b)), 65000.0);
    // A power of 2 above the largest, and at least that of the smallest exponent.
    let exponent = max(i32(floor(log2(max(most, 1e-9)))) + 1, -15);
    let steps = exp2(f32(9 - exponent));
    let parts = vec3<u32>(min(round(max(light, vec3<f32>(0.0)) * steps), vec3<f32>(511.0)));
    return parts.r | (parts.g << 9u) | (parts.b << 18u) | (u32(exponent + 15) << 27u);
}

fn unpacked(number: u32) -> vec3<f32> {
    let parts = vec3<f32>(vec3<u32>(number, number >> 9u, number >> 18u) & vec3<u32>(511u));
    return parts * exp2(f32(number >> 27u) - 24.0);
}

/// Part that the new measurement of the distances has.
fn new_part(samples: f32) -> f32 {
    return 2.0 / (samples + 2.0);
}

/// Direction that a pixel of a probe stands for. Pixels on the border stand for the
/// direction on the other side of the edge, so that the GPU can mix neighbours there.
fn pixel_direction(pixel: vec2<u32>, size: u32) -> vec3<f32> {
    let inner = f32(size - 2u);
    var place = (vec2<f32>(pixel) - 0.5) / inner * 2.0 - 1.0;
    if abs(place.x) > 1.0 {
        place = vec2<f32>(sign(place.x) * 2.0 - place.x, -place.y);
    }
    if abs(place.y) > 1.0 {
        place = vec2<f32>(-place.x, sign(place.y) * 2.0 - place.y);
    }
    return oct_decode(place);
}

fn tile_origin(index: u32, size: u32) -> vec2<u32> {
    return vec2<u32>(index % PROBE_COLUMNS, index / PROBE_COLUMNS) * size;
}

/// Reads the rays of the probe in `slot`, a part of them in each of the `invocations`.
fn layer_rays(layer: u32) -> u32 {
    let each = probe_grids.now.update_count * probe_grids.now.rays;
    return each + 2u * GLOW_RAYS * probe_grids.now.update_count + layer * each;
}

fn read_rays(slot: u32, local: u32, invocations: u32) {
    let turn = turn_of_probe(probe_in_slot(slot));
    let count = min(probe_grids.now.rays, MOST_RAYS);
    for (var ray = local; ray < count; ray = ray + invocations) {
        directions[ray] = ray_direction(ray, turn);
        found[ray] = rays[slot * probe_grids.now.rays + ray];
        for (var layer = 0u; layer < LAYERS; layer = layer + 1u) {
            if ((probe_grids.active_layers >> layer) & 1u) != 0u {
                changed[layer * MOST_RAYS + ray] = rays[layer_rays(layer) + slot * probe_grids.now.rays + ray].rgb;
            }
        }
    }
}

@compute @workgroup_size(8, 8)
fn update_light(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) pixel: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
) {
    read_rays(group.x, local, LIGHT_PIXELS * LIGHT_PIXELS);
    workgroupBarrier();
    let index = probe_in_slot(group.x);
    let samples = valid_samples(probe_states[index], index);
    let direction = pixel_direction(pixel.xy, LIGHT_PIXELS);
    var sum = vec3<f32>(0.0);
    var weights = 0.0;
    for (var ray = 0u; ray < min(probe_grids.now.rays, MOST_RAYS); ray = ray + 1u) {
        let weight = max(dot(direction, directions[ray]), 0.0);
        sum += weight * found[ray].rgb;
        weights += weight;
    }
    let place = index * LIGHT_PIXELS * LIGHT_PIXELS + pixel.y * LIGHT_PIXELS + pixel.x;
    var measured = sum / max(weights, 1e-5);
    let glows = probe_grids.now.update_count * probe_grids.now.rays + group.x * 2u * GLOW_RAYS;
    for (var i = 0u; i < GLOW_RAYS; i = i + 1u) {
        let facing = max(dot(direction, rays[glows + 2u * i + 1u].xyz), 0.0);
        measured += facing / 3.14159265359 * rays[glows + 2u * i].rgb;
    }
    if group.x >= work.count { return; }
    let rested = samples >= probe_grids.rest_total;
    var memory = light_memory[place];
    if !rested {
        memory = averaged(memory, samples, measured);
        light_memory[place] = memory;
    }
    let tile = tile_origin(index, LIGHT_PIXELS) + pixel.xy;
    var all = memory.light;
    let new_scene = probe_grids.geometry != 0u && work.probes[index].y != probe_grids.geometry;
    for (var layer = 0u; layer < LAYERS; layer = layer + 1u) {
        let at = layer * probe_grids.old_states * 64u + place;
        var known = layer_memory[at].average;
        if samples < 1.0 { known = vec4<f32>(0.0); }
        if ((probe_grids.active_layers >> layer) & 1u) != 0u {
            var light = vec3<f32>(0.0);
            for (var ray = 0u; ray < min(probe_grids.now.rays, MOST_RAYS); ray = ray + 1u) {
                light += max(dot(direction, directions[ray]), 0.0) * changed[layer * MOST_RAYS + ray];
            }
            light /= max(weights, 1e-5);
            var often = known.a;
            if ((probe_grids.moving >> layer) & 1u) != 0u { often = min(often, probe_grids.move_keep); }
            if layer == 0u && new_scene { often = min(often, 4.0); }
            // A layer has no light of before to forget, so its measurements soon count more evenly
            // than those of `new_light_part`: a quarter less noise.
            let part = select(min(4.0 / (often + 8.0), 2.0 / (often + 2.0)), 1.0, often < 1.0);
            known = vec4<f32>(mix(known.rgb, light, part), often + 1.0);
            layer_memory[at] = LayerPixel(known, vec4<f32>(light, 1.0));
            textureStore(last_light, tile, 1u + layer, vec4<f32>(light, 1.0));
        } else if samples < 1.0 {
            layer_memory[at] = LayerPixel(vec4<f32>(0.0), vec4<f32>(0.0));
        }
        all += known.rgb;
    }
    if rested {
        textureStore(light_picture, tile, vec4<f32>(clamp(all, vec3<f32>(0.0), vec3<f32>(65504.0)), 1.0));
        return;
    }
    if samples + 1.0 >= probe_grids.rest_total { measured = memory.light; }
    // Not more than the picture can store.
    let most = vec3<f32>(65504.0);
    let to = tile_origin(index, LIGHT_PIXELS) + pixel.xy;
    textureStore(light_picture, to, vec4<f32>(clamp(all, vec3<f32>(0.0), most), 1.0));
    // The rays take what was measured last, and not the average. Probes read each other: with the
    // average, they would give each other the light of a lamp that is off for good (issue #1322).
    textureStore(last_light, to, 0u, vec4<f32>(min(measured, most), 1.0));
}

@compute @workgroup_size(16, 16)
fn update_depth(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) pixel: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
) {
    read_rays(group.x, local, DEPTH_PIXELS * DEPTH_PIXELS);
    workgroupBarrier();
    let index = probe_in_slot(group.x);
    if group.x >= work.count { return; }
    var samples = valid_distances(probe_states[index], index);
    let new_scene = probe_grids.geometry != 0u && work.probes[index].y != probe_grids.geometry;
    if new_scene { samples = min(samples, 4.0); }
    let direction = pixel_direction(pixel.xy, DEPTH_PIXELS);
    // Larger distances than that between probes in opposite corners are never asked for.
    let limit = 2.0 * probe_place(index).spacing;
    var sum = vec2<f32>(0.0);
    var weights = 0.0;
    for (var ray = 0u; ray < min(probe_grids.now.rays, MOST_RAYS); ray = ray + 1u) {
        let weight = pow(max(dot(direction, directions[ray]), 0.0), 50.0);
        if weight > 0.001 {
            var distance = found[ray].a;
            // Seen from inside, a wall has to look close, so that no light comes through.
            distance = min(select(distance, -0.2 * distance, distance < 0.0), limit);
            sum += weight * vec2<f32>(distance, distance * distance);
            weights += weight;
        }
    }
    let place = index * DEPTH_PIXELS * DEPTH_PIXELS + pixel.y * DEPTH_PIXELS + pixel.x;
    var value = depth_memory[place];
    if weights > 0.0 {
        value = mix(value, sum / weights, new_part(samples));
    } else if samples < 1.0 {
        value = vec2<f32>(limit, limit * limit);
    }
    depth_memory[place] = value;
    textureStore(depth_picture, tile_origin(index, DEPTH_PIXELS) + pixel.xy, vec4<f32>(value, 0.0, 1.0));
}

/// Counts the measurement, moves the probe out of walls, and finds out whether it is of
/// use.
@compute @workgroup_size(64)
fn update_state(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x == 0u {
        work.cursor = work.next_cursor;
        work.epoch = work.next_epoch;
    }
    if id.x >= work.count {
        return;
    }
    let index = probe_in_slot(id.x);
    let place = probe_place(index);
    let spacing = place.spacing;
    var state = probe_states[index];
    let samples = valid_samples(state, index);
    var distances = min(valid_distances(state, index) + 1.0, 255.0);
    let turn = turn_of_probe(index);
    // Measured from another light on, it is new anyway.
    let due = select(0u, work.probes[index].x & RENEWAL_DUE, samples >= probe_grids.rest_total);
    let times = (measurement(index) + 1u) | due;
    if begins_anew(state, index) {
        state = ProbeState(vec3<f32>(0.0), 0.0, place.name, 0u);
    }
    if probe_grids.geometry != 0u && work.probes[index].y != probe_grids.geometry { distances = min(distances, 5.0); }
    state.samples = select(samples, samples + 1.0, samples < probe_grids.rest_total);
    var moves = (state.flags >> 1u) & 7u;

    var backs = 0.0;
    var closest_back = FAR;
    var closest_front = FAR;
    var farthest_front = 0.0;
    var back_direction = vec3<f32>(0.0);
    var front_direction = vec3<f32>(0.0);
    var free_direction = vec3<f32>(0.0);
    // Directions in which the probe sees the back of a face that it lies on.
    var touching = vec3<f32>(0.0);
    for (var ray = 0u; ray < probe_grids.now.rays; ray = ray + 1u) {
        let distance = rays[id.x * probe_grids.now.rays + ray].a;
        let direction = ray_direction(ray, turn);
        if distance < 0.0 {
            backs += 1.0;
            if -distance <= TOUCHING {
                touching += direction;
            }
            if -distance < closest_back {
                closest_back = -distance;
                back_direction = direction;
            }
        } else {
            if distance < closest_front {
                closest_front = distance;
                front_direction = direction;
            }
            if distance > farthest_front {
                farthest_front = distance;
                free_direction = direction;
            }
        }
    }
    let inside = backs / f32(probe_grids.now.rays) > 0.25;

    if moves < MAX_MOVES {
        var step = vec3<f32>(0.0);
        if inside {
            // Through the closest wall, and a little further. A probe that lies on a face sees
            // its back at distance 0 in half of all directions; the shortest way through it is
            // then the middle of them, the normal of the face (ADR-0107).
            let on_face = length(touching) > 1.0;
            let through = select(back_direction, normalize(touching), on_face);
            step = through * (closest_back / spacing + 0.1);
        } else if closest_front < 0.2 * spacing && dot(front_direction, free_direction) < 0.5 {
            // Away from a wall that is too close.
            let room = min(farthest_front / spacing, 1.0);
            step = free_direction * min(0.2, 0.5 * room);
        }
        let offset = state.offset + step;
        moves += 1u;
        if any(step != vec3<f32>(0.0)) && all(abs(offset) < vec3<f32>(MAX_OFFSET)) {
            state.offset = offset;
            // What was measured belongs to the old place.
            state.samples = 0.0;
            distances = 0.0;
        } else {
            moves = MAX_MOVES;
        }
    }
    let use_flag = select(1u, 0u, inside);
    state.flags = use_flag | (moves << 1u) | stamp_of_now() | (u32(distances) << 24u);
    probe_states[index] = state;
    // How much of the light around the probe is what changed.
    var change = 0.0;
    for (var ray = 0u; ray < probe_grids.now.rays; ray = ray + 1u) {
        for (var layer = 0u; layer < LAYERS; layer = layer + 1u) {
            if ((probe_grids.active_layers >> layer) & 1u) != 0u {
                let light = abs(rays[layer_rays(layer) + id.x * probe_grids.now.rays + ray].rgb);
                change += light.r + light.g + light.b;
            }
        }
    }
    change /= f32(probe_grids.now.rays);
    var base = 0.0;
    for (var i = 0u; i < 64u; i = i + 1u) {
        let light = light_memory[index * 64u + i].light;
        base += (light.r + light.g + light.b) / 64.0;
    }
    let part = change / max(change + base, 1e-9);
    work.probes[index] = vec4<u32>(times, probe_grids.geometry, bitcast<u32>(part), probe_grids.change);
}
