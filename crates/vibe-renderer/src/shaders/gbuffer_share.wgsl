// The second picture of the G-buffer in a frame with a clear coat whose surfaces are lit as they
// are drawn (ADR-0223). No picture has the base colour then, and none has room for the coat. So
// this one holds what the reflections on the screen need in the end: the part of the
// surroundings that the surface reflects to the camera, less what the coat over it takes.

/// Roughness (x), and that part (yzw). `cosines` are those between the direction to the camera and
/// the normals with and without the normal map.
fn reflectance_of(
    roughness: f32,
    base_color: vec3<f32>,
    metallic: f32,
    coat: vec2<f32>,
    cosines: vec2<f32>,
) -> vec4<f32> {
    var share = environment_brdf(mix(vec3<f32>(0.04), base_color, metallic), roughness, cosines.x);
    if coat.x > 0.0 {
        let taken = environment_brdf(vec3<f32>(0.04), max(coat.y, 0.04), cosines.y).x;
        share *= 1.0 - coat.x * taken;
    }
    return vec4<f32>(roughness, share);
}

/// The direction to the camera, as `toward_viewer` of the surfaces has it. `shader::gbuffer` adds
/// the place to what the vertices give.
fn viewer_of(in: VertexOutput) -> vec3<f32> {
    if camera.projection[3].w != 0.0 {
        return normalize(vec3<f32>(camera.view[0].z, camera.view[1].z, camera.view[2].z));
    }
    return normalize(camera.camera_position.xyz - in.world_position);
}
