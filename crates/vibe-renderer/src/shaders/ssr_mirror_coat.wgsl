// What a pixel mirrors, for the reflections on the screen, in a frame with a clear coat
// (ADR-0223). `COAT_ON_SCREEN` stands before this file.

/// The normal in view space, folded, and the roughness of what mirrors: of the coat, which is
/// smooth over the normal map, where the pixel has one.
fn mirror_of(normals: vec4<f32>, reflectance: vec4<f32>) -> vec3<f32> {
    if COAT_ON_SCREEN && reflectance.y > 0.002 {
        return vec3<f32>(normals.zw, max(reflectance.z, 0.04));
    }
    return vec3<f32>(normals.xy, reflectance.r);
}
