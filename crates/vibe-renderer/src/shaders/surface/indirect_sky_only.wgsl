// Indirect light: the sky alone. One version of the slot `indirect_light`.
// Defines `light_around` and `sky_seen_by_coat`.

/// Light from the sky.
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
    var sky = vec3<f32>(0.0);
    if local.a < 1.0 {
        sky = sample_prefiltered(reflected, roughness);
    }
    result.mirrored = local.rgb + sky * (1.0 - local.a);
    return result;
}

/// How open the sky is to a clear coat: it sees the whole sky.
fn sky_seen_by_coat(position: vec3<f32>, reflected: vec3<f32>, roughness: f32) -> f32 {
    return 1.0;
}
