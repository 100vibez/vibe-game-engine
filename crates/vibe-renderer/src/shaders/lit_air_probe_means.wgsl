// The light from all sides of each probe, so that the cells of the air do not each find it anew
// (ADR-0190). Joined with probes.wgsl, probe_common.wgsl and octahedral.wgsl.

@group(0) @binding(0) var means_out: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(3) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(4) var<storage, read> probe_states: array<ProbeState>;
@group(0) @binding(5) var probe_light: texture_2d_array<f32>;
@group(0) @binding(6) var probe_depth: texture_2d_array<f32>;
@group(0) @binding(7) var probe_sampler: sampler;
@group(0) @binding(8) var<storage, read> probe_volumes: array<ProbeVolume>;

/// The light on a matt surface at a probe, that faces a corner of a tetrahedron.
fn light_on_side(index: u32, side: vec3<f32>, layer: u32) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(probe_light));
    let uv = probe_uv(index, oct_encode(side), PROBE_LIGHT_SIZE, size);
    return textureSampleLevel(probe_light, probe_sampler, uv, layer, 0.0).rgb;
}

/// The mean of the light on four such surfaces. Light from any direction then counts between 0.82
/// and 1.15 of what it should. With one surface up and one down it was between 0 and 2, and the
/// air beside windows was too dark.
@compute @workgroup_size(8, 8, 1)
fn fill_means(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(means_out)) {
        return;
    }
    let index = id.x + id.y * PROBE_COLUMNS;
    let above = light_on_side(index, vec3<f32>(1.0, 1.0, 1.0), id.z)
        + light_on_side(index, vec3<f32>(-1.0, 1.0, -1.0), id.z);
    let below = light_on_side(index, vec3<f32>(1.0, -1.0, -1.0), id.z)
        + light_on_side(index, vec3<f32>(-1.0, -1.0, 1.0), id.z);
    textureStore(means_out, id.xy, id.z, vec4<f32>(0.25 * (above + below), 1.0));
}
