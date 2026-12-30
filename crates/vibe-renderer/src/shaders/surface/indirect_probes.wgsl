// Indirect light: probes, which measure the light around them. One version of the slot
// `indirect_light`. Defines `light_around` and `sky_seen_by_coat`. Joined with a
// version of `light_from_probes`: `probes_grid.wgsl`, `probes_volumes.wgsl` or
// `surface/probes_screen.wgsl`.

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
    result.behind = sky_behind(N);
    // Reflection probes cover the sky with what they saw (ADR-0095). Where they cover all of
    // it, the sky is not read.
    let local = light_from_reflection_probes(position, reflected, roughness);
    let open_sky = local.a < 1.0;
    var sky_light = vec3<f32>(0.0);
    if open_sky {
        sky_light = sample_prefiltered(reflected, roughness);
    }
    let probes = light_from_probes(position, flat_normal, V, N, reflected);
    if probes.trust > 0.0 {
        result.matt = mix(result.matt, probes.first, probes.trust);
        // Where probes know the light, the far side is taken to get what the near side gets.
        result.behind = mix(result.behind, probes.first, probes.trust);
        if open_sky {
            let brightness = vec3<f32>(0.2126, 0.7152, 0.0722);
            let sky = dot(sample_irradiance_level(reflected), brightness);
            let open = clamp(dot(probes.second, brightness) / max(sky, 1e-4), 0.0, 1.0);
            let rough = smoothstep(0.3, 0.9, roughness);
            let mirrored = mix(sky_light * open, probes.second, rough);
            sky_light = mix(sky_light, mirrored, probes.trust);
            sky_open = mix(1.0, open, probes.trust);
        }
    }
    result.mirrored = local.rgb + sky_light * (1.0 - local.a);
    return result;
}

/// How open the sky is to a clear coat: as the probes found it for the surface below.
fn sky_seen_by_coat(position: vec3<f32>, reflected: vec3<f32>, roughness: f32) -> f32 {
    return sky_open;
}
