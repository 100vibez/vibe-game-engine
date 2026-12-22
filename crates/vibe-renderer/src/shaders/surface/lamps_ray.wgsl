// Header: lamp index, width, height, blend weight, then one f32 visibility per pixel.
@group(6) @binding(17) var<storage, read> lamp_visibility: array<u32>;

fn lamp_reaches(lamp: Lamp, lamp_index: u32, pixel: vec2i, world_pos: vec3f, normal: vec3f, light_vec: vec3f) -> f32 {
    let blend = bitcast<f32>(lamp_visibility[3]);
    if lamp_index == lamp_visibility[0] && blend > 0.0 {
        let index = 4u + u32(pixel.y) * lamp_visibility[1] + u32(pixel.x);
        let visibility = bitcast<f32>(lamp_visibility[index]);
        if blend >= 1.0 {
            return visibility;
        }
        return mix(lamp_map_reaches(lamp, world_pos, normal, light_vec), visibility, blend);
    }
    return lamp_map_reaches(lamp, world_pos, normal, light_vec);
}
