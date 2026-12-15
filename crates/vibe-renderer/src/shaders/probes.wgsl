// Reading the light that probes have measured. Added to the end of every shader that
// needs it, together with probe_common.wgsl. That shader declares:
//
//   var<uniform> probe_grid: ProbeGrid;
//   var<storage, read> probe_states: array<ProbeState>;
//   var probe_light: texture_2d<f32>;
//   var probe_depth: texture_2d<f32>;
//   var probe_sampler: sampler;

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
    let seen = textureSampleLevel(probe_depth, probe_sampler, uv, 0.0).xy;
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

/// Light that arrives at a surface from around two directions.
///
/// All eight probes around the place count, each by its closeness and by
/// `probe_visibility`, as in DDGI. Fewer are not enough: at the foot of a wall, the probes
/// on one side of the cell can all be inside the floor or behind the wall, and then the
/// light of what is behind it would come through.
fn light_from_probes(
    position: vec3<f32>,
    normal: vec3<f32>,
    to_viewer: vec3<f32>,
    first: vec3<f32>,
    second: vec3<f32>,
) -> ProbeLight {
    let nothing = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    // Depths are least certain right at a surface, so the point is moved away from it.
    let biased = position + (normal * 0.2 + to_viewer * 0.8) * 0.225 * probe_grid.spacing;
    let place = biased / probe_grid.spacing;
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
    // Cells keep their place in the buffers while the grid moves with the camera, so cells
    // are wrapped into the grid. The other corners are wrapped from the first one, which
    // takes no division.
    let count = probe_grid.count;
    let wrapped_base = ((base % count) + count) % count;
    var first_sum = vec3<f32>(0.0);
    var second_sum = vec3<f32>(0.0);
    var weights = 0.0;
    // Without a branch around a probe that is not used: it gets no weight, and the reads
    // of all eight probes can wait for memory together.
    for (var i = 0; i < 8; i = i + 1) {
        let corner = vec3<i32>(i & 1, (i >> 1u) & 1, i >> 2u);
        let cell = base + corner;
        let wrapped = select(wrapped_base + corner, vec3<i32>(0), wrapped_base + corner >= count);
        let index = u32(wrapped.x + count.x * (wrapped.y + count.y * wrapped.z));
        let state = probe_states[index];
        let used = state.samples >= 1.0 && (state.flags & 1u) != 0u && all(state.cell == cell);
        let probe = (vec3<f32>(cell) + state.offset) * probe_grid.spacing;
        // Close probes count more (trilinear).
        let close = max(mix(1.0 - between, between, vec3<f32>(corner)), vec3<f32>(0.001));
        let seen = probe_visibility(index, probe, position, biased, normal, depth_size);
        let weight = select(0.0, seen * close.x * close.y * close.z, used);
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
