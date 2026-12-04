// Reading the light that probes have measured. Added to the end of every shader that
// needs it, together with probe_common.wgsl. That shader declares:
//
//   var<uniform> probe_grid: ProbeGrid;
//   var<storage, read> probe_states: array<ProbeState>;
//   var probe_light: texture_2d<f32>;
//   var probe_depth: texture_2d<f32>;
//   var probe_sampler: sampler;

fn probe_index(cell: vec3<i32>) -> u32 {
    // Cells keep their place in the buffers while the grid moves with the camera.
    let wrapped = ((cell % probe_grid.count) + probe_grid.count) % probe_grid.count;
    return u32(wrapped.x + probe_grid.count.x * (wrapped.y + probe_grid.count.y * wrapped.z));
}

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

/// Light that arrives at a surface from around two directions.
fn light_from_probes(
    position: vec3<f32>,
    normal: vec3<f32>,
    to_viewer: vec3<f32>,
    first: vec3<f32>,
    second: vec3<f32>,
) -> ProbeLight {
    let nothing = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    if probe_grid.enabled == 0u {
        return nothing;
    }
    // Depths are least certain right at a surface, so the point is moved away from it.
    let bias = (normal * 0.2 + to_viewer * 0.8) * 0.225 * probe_grid.spacing;
    let place = (position + bias) / probe_grid.spacing;
    let base = vec3<i32>(floor(place));
    let between = place - floor(place);
    let inner = vec3<f32>(base - probe_grid.first_cell) + between;
    let end = vec3<f32>(probe_grid.count - 1);
    let to_border = min(inner, end - inner);
    let border = min(to_border.x, min(to_border.y, to_border.z));
    if border <= 0.0 {
        return nothing;
    }

    let light_size = vec2<f32>(textureDimensions(probe_light));
    let depth_size = vec2<f32>(textureDimensions(probe_depth));
    let first_place = oct_encode(first);
    let second_place = oct_encode(second);
    let both = any(first != second);
    var first_sum = vec3<f32>(0.0);
    var second_sum = vec3<f32>(0.0);
    var weights = 0.0;
    // The cube between eight probes consists of six tetrahedra. The place is in one of
    // them, so that four probes are enough. They are on the way from the first corner to
    // the last, along the axis with the largest part first.
    let x_first = between.x >= between.y;
    let largest = max(between.x, max(between.y, between.z));
    let smallest = min(between.x, min(between.y, between.z));
    let middle = between.x + between.y + between.z - largest - smallest;
    var one = vec3<i32>(0);
    if between.z > between.x && between.z > between.y {
        one.z = 1;
    } else if x_first {
        one.x = 1;
    } else {
        one.y = 1;
    }
    var two = vec3<i32>(1);
    if between.z <= between.x && between.z <= between.y {
        two.z = 0;
    } else if x_first {
        two.y = 0;
    } else {
        two.x = 0;
    }
    let corners = array<vec3<i32>, 4>(vec3<i32>(0), one, two, vec3<i32>(1));
    let parts = vec4<f32>(1.0 - largest, largest - middle, middle - smallest, smallest);
    for (var i = 0; i < 4; i = i + 1) {
        let corner = corners[i];
        let cell = base + corner;
        let index = probe_index(cell);
        let state = probe_states[index];
        if state.samples < 1.0 || (state.flags & 1u) == 0u || any(state.cell != cell) {
            continue;
        }
        let probe = (vec3<f32>(cell) + state.offset) * probe_grid.spacing;

        // Close probes count more.
        var weight = max(parts[i], 0.001);

        // Probes behind the surface count little.
        let front = (dot(normalize(probe - position), normal) + 1.0) * 0.5;
        weight *= front * front + 0.2;

        // Probes that do not see the place hardly count (Chebyshev, as in variance
        // shadow maps).
        let from_probe = place * probe_grid.spacing - probe;
        let distance = length(from_probe);
        let uv = probe_uv(index, oct_encode(from_probe / max(distance, 1e-5)), PROBE_DEPTH_SIZE, depth_size);
        let seen = textureSampleLevel(probe_depth, probe_sampler, uv, 0.0).xy;
        if distance > seen.x {
            let variance = abs(seen.x * seen.x - seen.y);
            let beyond = distance - seen.x;
            let visible = variance / (variance + beyond * beyond);
            weight *= max(visible * visible * visible, 0.0001);
        }

        // Make small weights smaller, without a step.
        if weight < 0.2 {
            weight *= weight * weight / 0.04;
        }
        weight = max(weight, 1e-7);
        let first_uv = probe_uv(index, first_place, PROBE_LIGHT_SIZE, light_size);
        first_sum += weight * textureSampleLevel(probe_light, probe_sampler, first_uv, 0.0).rgb;
        if both {
            let second_uv = probe_uv(index, second_place, PROBE_LIGHT_SIZE, light_size);
            second_sum += weight * textureSampleLevel(probe_light, probe_sampler, second_uv, 0.0).rgb;
        }
        weights += weight;
    }
    if weights <= 0.0 {
        return nothing;
    }
    let first_light = first_sum / weights;
    let second_light = select(first_light, second_sum / weights, both);
    return ProbeLight(first_light, second_light, clamp(border * 2.0, 0.0, 1.0));
}
