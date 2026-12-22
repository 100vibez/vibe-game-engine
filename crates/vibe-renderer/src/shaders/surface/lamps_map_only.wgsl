// Map visibility for ordinary surfaces.
fn lamp_reaches(lamp: Lamp, lamp_index: u32, pixel: vec2i, world_pos: vec3f, normal: vec3f, light_vec: vec3f) -> f32 {
    return lamp_map_reaches(lamp, world_pos, normal, light_vec);
}
