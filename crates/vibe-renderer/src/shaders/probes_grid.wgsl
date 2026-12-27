// Reading the light of the probes of the grid alone, for a scene without volumes of probes.
// One version of `light_from_probes`; `probes_volumes.wgsl` is the other. Joined with
// probes.wgsl and probe_common.wgsl.

// No volumes and no probes at surfaces. `probe_common.wgsl` asks for them for measuring, which
// surfaces do not do.
fn volume_at(_v: u32) -> ProbeVolume {
    let none = vec3<f32>(0.0);
    return ProbeVolume(none, 1.0, vec3<i32>(0), 0u, none, none);
}

fn surface_probes() -> u32 {
    return 0u;
}

fn surface_place(_slot: u32) -> ProbePlace {
    return ProbePlace(vec3<f32>(0.0), 1.0, vec3<i32>(-1), vec3<i32>(-1));
}

fn surface_in_order(order: u32) -> u32 {
    return order;
}

fn order_of_surface(slot: u32) -> u32 {
    return slot;
}

/// Light that arrives at a surface from around two directions, from the grid; while the
/// picture passes from the copy of the probes, mixed with the copy's (ADR-0140).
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
    let now = light_in_cage(grid_cage(probes_now()), position, normal, to_viewer, first_place, second_place, both);
    if !reads_old_probes() {
        return now;
    }
    let old = light_in_cage(grid_cage(probes_old()), position, normal, to_viewer, first_place, second_place, both);
    return mix_probe_light(old, now, probe_grids.weight);
}
