// Indirect light: the sky alone. One version of the slot `indirect_light`.
// Defines `light_around`, which the shared part calls.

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
    result.mirrored = sample_prefiltered(reflected, roughness);
    // Reflection probes cover the sky with what they saw (ADR-0095).
    let local = light_from_reflection_probes(position, reflected, roughness);
    result.mirrored = local.rgb + result.mirrored * (1.0 - local.a);
    return result;
}
