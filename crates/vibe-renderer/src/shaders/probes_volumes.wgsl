// Reading the light of the probes of the volumes and of the grid (ADR-0119). One version of
// `light_from_probes`; `probes_grid.wgsl` is the other. Joined with probes_surfaces.wgsl,
// probes.wgsl and probe_common.wgsl.

/// The first two volumes that cover a place, densest first, and their weights. A volume
/// that is not there has the number of volumes, and the weight 1: then the grid is read.
struct CoveringVolumes {
    chosen: vec2<u32>,
    weights: vec2<f32>,
}

fn covering_volumes(position: vec3<f32>, which: ProbeSet) -> CoveringVolumes {
    let count = min(which.grid.volume_count, MAX_PROBE_VOLUMES);
    var covering = CoveringVolumes(vec2<u32>(count), vec2<f32>(1.0));
    for (var v = 0u; v < count; v = v + 1u) {
        let weight = probe_volume_weight(volume_at(which.volumes + v), position);
        if weight <= 0.0 {
            continue;
        }
        if covering.chosen.x == count {
            covering.chosen.x = v;
            covering.weights.x = weight;
            if weight >= 1.0 {
                break;
            }
        } else {
            covering.chosen.y = v;
            covering.weights.y = weight;
            break;
        }
    }
    return covering;
}

/// Light that arrives at a surface from around two directions.
///
/// The volumes count first, densest first, each as far as it covers the place and as far as
/// the one before it left room; the grid takes what is left (Majercik et al. 2021, section
/// 7.3). At most two sets of eight probes are read: inside a volume one, at its border two.
/// While the picture passes from the copy of the probes, the copy is read too, and mixed in
/// (ADR-0140).
fn light_from_probes(
    position: vec3<f32>,
    normal: vec3<f32>,
    to_viewer: vec3<f32>,
    first: vec3<f32>,
    second: vec3<f32>,
) -> ProbeLight {
    let first_place = oct_encode(first);
    let second_place = oct_encode(second);
    let both = any(first != second);
    let now = light_of_set(probes_now(), position, normal, to_viewer, first_place, second_place, both);
    if !reads_old_probes() {
        return now;
    }
    let old = light_of_set(probes_old(), position, normal, to_viewer, first_place, second_place, both);
    return mix_probe_light(old, now, probe_grids.weight);
}

/// `light_from_probes` from one set of probes.
fn light_of_set(
    which: ProbeSet,
    position: vec3<f32>,
    normal: vec3<f32>,
    to_viewer: vec3<f32>,
    first_place: vec2<f32>,
    second_place: vec2<f32>,
    both: bool,
) -> ProbeLight {
    if surface_probes() > 0u {
        return light_with_surfaces(which, AskedLight(position, normal, to_viewer, first_place, second_place, both));
    }
    // The first two volumes that cover the place. Only their weights are computed here, so
    // that the probes are read outside of the loop.
    let count = min(which.grid.volume_count, MAX_PROBE_VOLUMES);
    let covering = covering_volumes(position, which);
    let chosen = covering.chosen;
    let weights = covering.weights;
    let near = light_in_cage(cage_of(chosen.x, which), position, normal, to_viewer, first_place, second_place, both);
    let share = weights.x * near.trust;
    if chosen.x == count || share >= 1.0 {
        return near;
    }
    // At the border: the next volume, or the grid.
    let next = light_in_cage(cage_of(chosen.y, which), position, normal, to_viewer, first_place, second_place, both);
    let next_share = (1.0 - share) * weights.y * next.trust;
    let trust = share + next_share;
    if trust <= 0.0 {
        return near;
    }
    let first_light = (share * near.first + next_share * next.first) / trust;
    let second_light = (share * near.second + next_share * next.second) / trust;
    return ProbeLight(first_light, second_light, trust);
}

/// The probes of volume `v` of a which, or of its grid when there is no such volume.
fn cage_of(v: u32, which: ProbeSet) -> ProbeCage {
    if v < min(which.grid.volume_count, MAX_PROBE_VOLUMES) {
        return volume_cage(volume_at(which.volumes + v), which);
    }
    return grid_cage(which);
}
