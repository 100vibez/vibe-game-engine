// The second picture of the G-buffer in a frame without a clear coat.

/// Roughness (x), and the light that the surface reflects straight back (yzw).
fn reflectance_of(
    roughness: f32,
    base_color: vec3<f32>,
    metallic: f32,
    coat: vec2<f32>,
    cosines: vec2<f32>,
) -> vec4<f32> {
    return vec4<f32>(roughness, mix(vec3<f32>(0.04), base_color, metallic));
}

/// The direction to the camera, which no version but the one for coats under forward lighting
/// needs.
fn viewer_of(in: VertexOutput) -> vec3<f32> {
    return vec3<f32>(0.0);
}
