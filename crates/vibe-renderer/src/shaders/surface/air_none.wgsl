// The air between the camera and a surface: none. One version of the slot `air`.

/// The air between the camera and a place of the world: it lets all light through.
fn air_between(position: vec3<f32>) -> Air {
    return Air(vec3<f32>(1.0), vec3<f32>(0.0));
}
