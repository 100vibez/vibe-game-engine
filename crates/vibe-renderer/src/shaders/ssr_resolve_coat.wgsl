// The light that a pixel reflects straight back, in a frame with a clear coat (ADR-0223). The
// second picture of the G-buffer holds the coat, so that of the surface follows from its base
// colour and metallic. `COAT_ON_SCREEN` stands before this file.

@group(3) @binding(3) var gbuffer_base_color: texture_2d<f32>;

/// The reflectance (rgb), and how much of it counts (a): a coat may cover a part, and the surface
/// under it gives what the coat lets through. `viewer` is the direction to the camera.
fn reflected_part(reflectance: vec4<f32>, pixel: vec2<i32>, viewer: vec3<f32>) -> vec4<f32> {
    let coat = reflectance.yz;
    if COAT_ON_SCREEN && coat.x > 0.002 {
        return vec4<f32>(vec3<f32>(0.04), coat.x);
    }
    let base_color = textureLoad(gbuffer_base_color, pixel, 0);
    var part = vec4<f32>(mix(vec3<f32>(0.04), base_color.rgb, base_color.a), 1.0);
    if coat.x > 0.0 {
        let normal = oct_decode(textureLoad(gbuffer_normal, pixel, 0).zw);
        let cosine = saturate(dot(normal, viewer));
        part.a -= coat.x * environment_brdf(vec3<f32>(0.04), max(coat.y, 0.04), cosine).x;
    }
    return part;
}
