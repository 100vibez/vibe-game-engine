// The part of the surroundings that a pixel reflects, in a frame with a clear coat whose surfaces
// are lit as they are drawn (ADR-0223). The G-buffer holds it as it is (`gbuffer_share.wgsl`).

fn reflected_share(
    reflectance: vec4<f32>,
    pixel: vec2<i32>,
    cosine: f32,
    viewer: vec3<f32>,
) -> vec3<f32> {
    return reflectance.gba;
}
