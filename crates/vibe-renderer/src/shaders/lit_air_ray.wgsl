// The rays of the view along which the light in the air is filled. The shader declares `camera`.

struct AirRay {
    start: vec3<f32>,
    direction: vec3<f32>,
}

/// The ray through a place of the picture. Those of an orthographic view are parallel, and each
/// starts on the plane of the camera.
fn air_ray(uv: vec2<f32>) -> AirRay {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = camera.inverse_view_proj * vec4<f32>(ndc, 0.0, 1.0);
    let far = camera.inverse_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    let first = near.xyz / near.w;
    let direction = normalize(far.xyz / far.w - first);
    return AirRay(first - direction * dot(first - camera.camera_position.xyz, direction), direction);
}
