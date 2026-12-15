// Reflections: no probes. One version of the slot `reflection_probes`. The sky gives all of the
// mirrored light.

/// Nothing, and no part of the mirrored light.
fn light_from_reflection_probes(
    position: vec3<f32>,
    reflected: vec3<f32>,
    roughness: f32,
) -> vec4<f32> {
    return vec4<f32>(0.0);
}
