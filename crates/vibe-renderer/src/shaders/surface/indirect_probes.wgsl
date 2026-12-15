// Indirect light: probes, which measure the light around them. One version of the slot
// `indirect_light`. Defines `light_around`, which the shared part calls. Joined with
// probes.wgsl and probe_common.wgsl.

@group(6) @binding(4) var<uniform> probe_grid: ProbeGrid;
@group(6) @binding(5) var<storage, read> probe_states: array<ProbeState>;
@group(6) @binding(6) var probe_light: texture_2d<f32>;
@group(6) @binding(7) var probe_depth: texture_2d<f32>;
@group(6) @binding(8) var probe_sampler: sampler;

/// Light from the sky, or what the probes know about it and about other surfaces.
///
/// The probes are too coarse for reflections. A smooth surface therefore mirrors the sky,
/// as bright as the probes find the light from that side, where no reflection probe covers it.
fn light_around(
    position: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    reflected: vec3<f32>,
    roughness: f32,
) -> Surroundings {
    var result: Surroundings;
    result.matt = sample_irradiance(N);
    result.mirrored = sample_prefiltered(reflected, roughness);
    let probes = light_from_probes(position, flat_normal, V, N, reflected);
    if probes.trust > 0.0 {
        let brightness = vec3<f32>(0.2126, 0.7152, 0.0722);
        let sky = dot(sample_irradiance_level(reflected), brightness);
        let open = clamp(dot(probes.second, brightness) / max(sky, 1e-4), 0.0, 1.0);
        let rough = smoothstep(0.3, 0.9, roughness);
        let mirrored = mix(result.mirrored * open, probes.second, rough);
        result.matt = mix(result.matt, probes.first, probes.trust);
        result.mirrored = mix(result.mirrored, mirrored, probes.trust);
    }
    // Reflection probes cover the sky with what they saw (ADR-0095).
    let local = light_from_reflection_probes(position, reflected, roughness);
    result.mirrored = local.rgb + result.mirrored * (1.0 - local.a);
    return result;
}
