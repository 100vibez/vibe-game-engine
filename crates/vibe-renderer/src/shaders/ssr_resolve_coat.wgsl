// The part of the surroundings that a pixel reflects, in a frame with a clear coat whose surfaces
// are lit afterwards (ADR-0223). The
// second picture of the G-buffer holds the coat, so that of the surface follows from its base
// colour and metallic. `COAT_ON_SCREEN` stands before this file.

@group(3) @binding(3) var gbuffer_base_color: texture_2d<f32>;

/// How much of the reflected light reaches the camera: from the coat, which may cover a part, or
/// from the surface under it, which gives what the coat lets through. `cosine` is that between
/// the direction to the camera, `viewer`, and the normal of the one that mirrors.
fn reflected_share(
    reflectance: vec4<f32>,
    pixel: vec2<i32>,
    cosine: f32,
    viewer: vec3<f32>,
) -> vec3<f32> {
    let coat = vec2<f32>(reflectance.y, max(reflectance.z, 0.04));
    let clear = vec3<f32>(0.04);
    if COAT_ON_SCREEN && coat.x > 0.002 {
        return environment_brdf(clear, coat.y, cosine) * coat.x;
    }
    let base_color = textureLoad(gbuffer_base_color, pixel, 0);
    let f0 = mix(clear, base_color.rgb, base_color.a);
    let share = environment_brdf(f0, reflectance.r, cosine);
    if coat.x <= 0.0 {
        return share;
    }
    let normal = oct_decode(textureLoad(gbuffer_normal, pixel, 0).zw);
    let taken = environment_brdf(clear, coat.y, saturate(dot(normal, viewer))).x;
    return share * (1.0 - coat.x * taken);
}
