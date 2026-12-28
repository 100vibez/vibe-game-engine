// What a pixel mirrors, for the reflections on the screen, in a frame without a clear coat.

/// The normal in view space, folded, and the roughness of what mirrors.
fn mirror_of(normals: vec4<f32>, reflectance: vec4<f32>) -> vec3<f32> {
    return vec3<f32>(normals.xy, reflectance.r);
}
