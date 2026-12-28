// The second picture of the G-buffer in a frame with a clear coat whose surfaces are lit as they
// are drawn (ADR-0223). There is no picture of the base colour then, so the reflectance stays
// here, less what the coat over it takes.

/// Roughness (x), and the light that the surface reflects straight back (yzw). `cosines` are those
/// between the direction to the camera and the normals with and without the normal map.
fn reflectance_of(
    roughness: f32,
    base_color: vec3<f32>,
    metallic: f32,
    coat: vec2<f32>,
    cosines: vec2<f32>,
) -> vec4<f32> {
    let f0 = mix(vec3<f32>(0.04), base_color, metallic);
    if coat.x <= 0.0 {
        return vec4<f32>(roughness, f0);
    }
    let taken = coat.x * environment_brdf(vec3<f32>(0.04), max(coat.y, 0.04), cosines.y).x;
    // The reflections on the screen turn it into light with the same two numbers.
    let own = environment_scale_bias(roughness, cosines.x);
    let left = ((f0 * own.x + own.y) * (1.0 - taken) - own.y) / max(own.x, 1e-3);
    return vec4<f32>(roughness, saturate(left));
}

/// The direction to the camera. `shader::gbuffer` adds the place to what the vertices give.
fn viewer_of(in: VertexOutput) -> vec3<f32> {
    return normalize(camera.camera_position.xyz - in.world_position);
}
