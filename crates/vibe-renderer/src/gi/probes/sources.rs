//! The shaders that measure the probes.

/// The shader that adds what the rays found to the probes.
pub(super) fn update_source() -> String {
    [
        shader_file!("probe_update.wgsl"),
        shader_file!("probe_turns.wgsl"),
        shader_file!("probe_common.wgsl"),
        shader_file!("probe_volume_list.wgsl"),
        shader_file!("probe_tables.wgsl"),
        shader_file!("probe_cells.wgsl"),
        shader_file!("octahedral.wgsl"),
    ]
    .concat()
}

/// The shader that measures the light at the probes.
pub(super) fn trace_source() -> String {
    [
        shader_file!("rays/bvh.wgsl"),
        shader_file!("probe_trace.wgsl"),
        shader_file!("probe_turns.wgsl"),
        shader_file!("probes_volumes.wgsl"),
        shader_file!("probes_surfaces.wgsl"),
        shader_file!("probe_volume_list.wgsl"),
        shader_file!("probe_tables.wgsl"),
        shader_file!("probe_cells.wgsl"),
        shader_file!("probes.wgsl"),
        shader_file!("probe_common.wgsl"),
        shader_file!("octahedral.wgsl"),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    // ADR-0140: the rays of the probes are told apart from the surfaces by a constant that only
    // their pipeline sets, so the shader has to declare it.
    #[test]
    fn the_shader_has_room_for_the_rays_of_a_probe() {
        let shader = shader_file!("probe_update.wgsl");
        let most = format!("const MOST_RAYS: u32 = {}u;", super::super::RAYS_PER_PROBE);
        assert!(shader.contains(&most));
    }

    #[test]
    fn the_shader_of_the_rays_is_valid_and_declares_its_constant() {
        let module = naga::front::wgsl::parse_str(&super::trace_source()).expect("parses");
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .expect("valid");
        let names: Vec<_> = module
            .overrides
            .iter()
            .filter_map(|(_, o)| o.name.as_deref())
            .collect();
        assert_eq!(names, ["PROBE_RAYS"]);
    }
}
