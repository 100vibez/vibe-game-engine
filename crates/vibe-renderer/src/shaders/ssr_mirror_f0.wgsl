// What a pixel mirrors, for the reflections on the screen, in a frame without a clear coat.

/// The normal in view space, folded, and the roughness of what mirrors.
fn mirror_of(normals: vec4<f32>, reflectance: vec4<f32>) -> vec3<f32> {
    // A surface that is left out (REQ-RND-175, `LEFT_OUT` in gbuffer.wgsl) is rougher than
    // every limit: it sends no ray, takes none and gives none to its neighbours.
    if normals.z > 1.5 {
        return vec3<f32>(normals.xy, 2.0);
    }
    return vec3<f32>(normals.xy, reflectance.r);
}
