/// What the air between the camera and a place does to the light from there: the part that
/// it lets through, and the light that it scatters towards the camera on the way. The slot
/// `air` gives it (`air_between`).
struct Air {
    through: vec3<f32>,
    light: vec3<f32>,
}

/// The light of a place as the camera receives it through `air`.
fn through_air(light: vec3<f32>, air: Air) -> vec3<f32> {
    return light * air.through + air.light;
}
