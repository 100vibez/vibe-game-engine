// The light that a pixel reflects straight back, in a frame without a clear coat.

fn reflected_part(reflectance: vec4<f32>, pixel: vec2<i32>, viewer: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(reflectance.gba, 1.0);
}
