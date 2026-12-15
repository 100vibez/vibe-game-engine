// Adds what the rays found to the probes. `probe_common.wgsl` is added to the end.

const FAR: f32 = 1e20;
const LIGHT_PIXELS: u32 = 8u;
const DEPTH_PIXELS: u32 = 16u;
// How often a probe counts as measured after a change. It goes on from what it knew, but
// follows the new light quickly.
const SAMPLES_AFTER_CHANGE: f32 = 4.0;
// How often a probe may be moved out of a wall.
const MAX_MOVES: u32 = 5u;
// Part of the spacing that a probe may be moved.
const MAX_OFFSET: f32 = 0.45;

@group(0) @binding(0) var<uniform> probe_grid: ProbeGrid;
@group(0) @binding(1) var<storage, read_write> probe_states: array<ProbeState>;
@group(0) @binding(2) var<storage, read> rays: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> light_memory: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> depth_memory: array<vec2<f32>>;
@group(0) @binding(5) var light_picture: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var depth_picture: texture_storage_2d<rgba16float, write>;


fn probe_in_slot(slot: u32) -> u32 {
    let count = probe_grid.count;
    return (probe_grid.first_probe + slot) % u32(count.x * count.y * count.z);
}

/// How often a probe was measured, as far as that is still true.
fn valid_samples(index: u32) -> f32 {
    let state = probe_states[index];
    if any(state.cell != cell_of_probe(index)) {
        return 0.0;
    }
    if (state.flags >> 4u) != (probe_grid.epoch & 0xfffffffu) {
        return min(state.samples, SAMPLES_AFTER_CHANGE);
    }
    return state.samples;
}

/// Part that the new measurement has. Later ones count more than early ones, which did not
/// yet know the light that bounces.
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

@compute @workgroup_size(8, 8)
fn update_light(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) pixel: vec3<u32>,
) {
    let index = probe_in_slot(group.x);
    let direction = pixel_direction(pixel.xy, LIGHT_PIXELS);
    var sum = vec3<f32>(0.0);
    var weights = 0.0;
    for (var ray = 0u; ray < probe_grid.rays; ray = ray + 1u) {
        let weight = max(dot(direction, ray_direction(ray)), 0.0);
        sum += weight * rays[group.x * probe_grid.rays + ray].rgb;
        weights += weight;
    }
    let place = index * LIGHT_PIXELS * LIGHT_PIXELS + pixel.y * LIGHT_PIXELS + pixel.x;
    let measured = sum / max(weights, 1e-5);
    let value = mix(light_memory[place].rgb, measured, new_part(valid_samples(index)));
    light_memory[place] = vec4<f32>(value, 1.0);
    textureStore(light_picture, tile_origin(index, LIGHT_PIXELS) + pixel.xy, vec4<f32>(value, 1.0));
}

@compute @workgroup_size(16, 16)
fn update_depth(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) pixel: vec3<u32>,
) {
    let index = probe_in_slot(group.x);
    let direction = pixel_direction(pixel.xy, DEPTH_PIXELS);
    // Larger distances than that between probes in opposite corners are never asked for.
    let limit = 2.0 * probe_grid.spacing;
    var sum = vec2<f32>(0.0);
    var weights = 0.0;
    for (var ray = 0u; ray < probe_grid.rays; ray = ray + 1u) {
        let weight = pow(max(dot(direction, ray_direction(ray)), 0.0), 50.0);
        if weight > 0.001 {
            var distance = rays[group.x * probe_grid.rays + ray].a;
            // Seen from inside, a wall has to look close, so that no light comes through.
            distance = min(select(distance, -0.2 * distance, distance < 0.0), limit);
            sum += weight * vec2<f32>(distance, distance * distance);
            weights += weight;
        }
    }
    let place = index * DEPTH_PIXELS * DEPTH_PIXELS + pixel.y * DEPTH_PIXELS + pixel.x;
    var value = depth_memory[place];
    let samples = valid_samples(index);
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
    if id.x >= probe_grid.update_count {
        return;
    }
    let index = probe_in_slot(id.x);
    let cell = cell_of_probe(index);
    var state = probe_states[index];
    if any(state.cell != cell) {
        state = ProbeState(vec3<f32>(0.0), 0.0, cell, 0u);
    }
    state.samples = valid_samples(index) + 1.0;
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
    for (var ray = 0u; ray < probe_grid.rays; ray = ray + 1u) {
        let distance = rays[id.x * probe_grid.rays + ray].a;
        let direction = ray_direction(ray);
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
    let inside = backs / f32(probe_grid.rays) > 0.25;

    if moves < MAX_MOVES {
        var step = vec3<f32>(0.0);
        if inside {
            // Through the closest wall, and a little further. A probe that lies on a face sees
            // its back at distance 0 in half of all directions; the shortest way through it is
            // then the middle of them, the normal of the face (ADR-0107).
            let on_face = length(touching) > 1.0;
            let through = select(back_direction, normalize(touching), on_face);
            step = through * (closest_back / probe_grid.spacing + 0.1);
        } else if closest_front < 0.2 * probe_grid.spacing && dot(front_direction, free_direction) < 0.5 {
            // Away from a wall that is too close.
            let room = min(farthest_front / probe_grid.spacing, 1.0);
            step = free_direction * min(0.2, 0.5 * room);
        }
        let offset = state.offset + step;
        moves += 1u;
        if any(step != vec3<f32>(0.0)) && all(abs(offset) < vec3<f32>(MAX_OFFSET)) {
            state.offset = offset;
            // What was measured belongs to the old place.
            state.samples = 0.0;
        } else {
            moves = MAX_MOVES;
        }
    }
    let use_flag = select(1u, 0u, inside);
    state.flags = use_flag | (moves << 1u) | ((probe_grid.epoch & 0xfffffffu) << 4u);
    probe_states[index] = state;
}
