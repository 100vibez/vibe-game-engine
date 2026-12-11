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
    return result;
}
