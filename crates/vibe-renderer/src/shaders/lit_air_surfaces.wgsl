// The light around the air from the probes at surfaces (ADR-0191). Joined with lit_air_probes.wgsl
// and probes_surfaces.wgsl.

/// How far the light of a cell reaches at a place in it, from 0 to 1. Most of the air has no such
/// probes. So where the cell beside this one has none, the light ends over half a cell, and not at
/// the side of it.
fn reach_in_cell(cell: SurfaceCell) -> f32 {
    let upper = cell.between >= vec3<f32>(0.5);
    let to_side = 2.0 * min(cell.between, 1.0 - cell.between);
    var reach = 1.0;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        var beside = cell.at;
        beside[axis] += select(-1, 1, upper[axis]);
        reach *= mix(to_side[axis], 1.0, surface_share(surface_row(cell.level, beside)));
    }
    return reach;
}

/// The light from all sides from the cell of `level` around a place in the air, as
/// `light_from_all_sides`.
fn air_in_surface_cell(which: ProbeSet, level: u32, place: vec3<f32>, to_eye: vec3<f32>) -> ProbeLight {
    let none = vec3<f32>(0.0);
    let away = min(TO_VIEWER * surface_spacing(level) / max(length(to_eye), 1e-3), 1.0);
    let position = place + to_eye * away;
    let cell = surface_cell(level, position);
    let share = surface_share(cell.row);
    if share <= 0.0 {
        return ProbeLight(none, none, 0.0);
    }
    let depth_size = vec2<f32>(textureDimensions(probe_depth));
    var sum = none;
    var weights = 0.0;
    for (var i = 0u; i < 8u; i = i + 1u) {
        let near = probe_of_surface(which, cell, position, position, none, i, depth_size);
        let tile = vec2<u32>(near.index % PROBE_COLUMNS, near.index / PROBE_COLUMNS);
        sum += near.weight * textureLoad(probe_means, tile, which.layer, 0).rgb;
        weights += near.weight;
    }
    if weights <= 0.0 {
        return ProbeLight(none, none, 0.0);
    }
    let light = sum * (1.0 / weights * PROBE_LIGHT_UNIT * probe_grids.exposure);
    return ProbeLight(light, light, share * reach_in_cell(cell));
}

/// The light around a place in the air from the probes at surfaces.
fn surfaces_around_air(which: ProbeSet, place: vec3<f32>, to_eye: vec3<f32>) -> ProbeLight {
    let at = surface_level(place);
    let widest = min(at.level + 1u, LAST_LEVEL);
    let far = max(length(to_eye), 1e-3);
    var level = narrowest_level(at.level, place, to_eye / far * TO_VIEWER, far / TO_VIEWER);
    var sum = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    for (; level <= widest && sum.trust < 1.0; level = level + 1u) {
        let weight = weight_of_level(at, level);
        if weight > 0.0 {
            sum = add_shared(sum, air_in_surface_cell(which, level, place, to_eye), weight);
        }
    }
    return ProbeLight(sum.first / max(sum.trust, 1e-6), sum.second / max(sum.trust, 1e-6), sum.trust);
}
