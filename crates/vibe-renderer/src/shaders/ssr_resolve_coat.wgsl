// The light that a pixel reflects straight back, in a frame with a clear coat (ADR-0223). The
// second picture of the G-buffer holds the coat, so that of the surface follows from its base
// colour and metallic. `COAT_ON_SCREEN` stands before this file.

@group(3) @binding(3) var gbuffer_base_color: texture_2d<f32>;

/// The reflectance (rgb), and how much of it counts (a): a coat may cover a part.
fn reflected_part(reflectance: vec4<f32>, pixel: vec2<i32>) -> vec4<f32> {
    if COAT_ON_SCREEN && reflectance.y > 0.002 {
        return vec4<f32>(vec3<f32>(0.04), reflectance.y);
    }
    let base_color = textureLoad(gbuffer_base_color, pixel, 0);
    return vec4<f32>(mix(vec3<f32>(0.04), base_color.rgb, base_color.a), 1.0);
}
