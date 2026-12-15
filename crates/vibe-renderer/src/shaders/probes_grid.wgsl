// Reading the light of the probes of the grid alone, for a scene without volumes of probes.
// One version of `light_from_probes`; `probes_volumes.wgsl` is the other. Joined with
// probes.wgsl and probe_common.wgsl.

// No volumes. `probe_common.wgsl` names them for measuring, which surfaces do not do.
var<private> probe_volumes: array<ProbeVolume, 1>;

/// Light that arrives at a surface from around two directions, from the grid.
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
    return light_in_cage(grid_cage(), position, normal, to_viewer, first_place, second_place, both);
}
