// The rays of the view along which the light in the air is filled. The shader declares `camera` and
// has place_of_depth.wgsl.

struct AirRay {
    start: vec3<f32>,
    direction: vec3<f32>,
}

/// The ray through a place of the picture. Those of an orthographic view are parallel, and each
/// starts on the plane of the camera.
fn air_ray(uv: vec2<f32>) -> AirRay {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let first = way_to_depth(ndc, 0.0);
    let direction = normalize(way_to_depth(ndc, 1.0) - first);
    let start = first - direction * dot(first, direction);
    return AirRay(camera.camera_position.xyz + start, direction);
}
