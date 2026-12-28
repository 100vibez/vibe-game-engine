// The second picture of the G-buffer in a frame with a clear coat (ADR-0223). What the surface
// reflects straight back follows from the base colour and the metallic of the third picture, so
// its channels are free for the coat.

/// Roughness (x), how much of a coat there is (y), and the roughness of the coat (z).
fn reflectance_of(
    roughness: f32,
    base_color: vec3<f32>,
    metallic: f32,
    coat: vec2<f32>,
    cosines: vec2<f32>,
) -> vec4<f32> {
    return vec4<f32>(roughness, coat, 0.0);
}

/// The direction to the camera, which no version but the one for coats under forward lighting
/// needs.
fn viewer_of(in: VertexOutput) -> vec3<f32> {
    return vec3<f32>(0.0);
}
