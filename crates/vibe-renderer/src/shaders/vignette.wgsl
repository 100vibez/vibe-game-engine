// The vignette (REQ-RND-101, ADR-0180), for tone mapping. Without it, tone mapping has
// `vignette_none.wgsl` in its place.

/// The light that a lens leaves at a place of the picture: the fourth power of the cosine of
/// the angle to the middle of the view, to the power of the strength.
fn with_vignette(light: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let place = uv * 2.0 - 1.0;
    let away = dot(place * place, params.vignette.yz);
    return light * exp2(-2.0 * params.vignette.x * log2(1.0 + away));
}
