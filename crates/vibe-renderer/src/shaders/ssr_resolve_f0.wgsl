// The part of the surroundings that a pixel reflects, in a frame without a clear coat.

/// How much of the reflected light reaches the camera, from the light that the surface reflects
/// straight back.
fn reflected_share(
    reflectance: vec4<f32>,
    pixel: vec2<i32>,
    cosine: f32,
    viewer: vec3<f32>,
) -> vec3<f32> {
    return environment_brdf(reflectance.gba, reflectance.r, cosine);
}
