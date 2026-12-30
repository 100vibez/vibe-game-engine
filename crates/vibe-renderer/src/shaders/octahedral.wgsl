// Directions on a sphere, stored as places on a square. Joined to every shader that needs it.

/// Unfolds a sphere to a square from -1 to 1 (octahedral map, Cigolle et al. 2014).
fn oct_encode(direction: vec3<f32>) -> vec2<f32> {
    let v = direction / (abs(direction.x) + abs(direction.y) + abs(direction.z));
    let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
    return select((1.0 - abs(v.yx)) * signs, v.xy, v.z >= 0.0);
}

/// The shape's normal (zw) of the G-buffer's picture of normals, without the mark of a surface
/// that is left out of the reflections of the screen: 3 on its first number, which is from -1
/// to 1 else (REQ-RND-175, `LEFT_OUT` in gbuffer.wgsl).
fn flat_part(stored: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(stored.x - select(0.0, 3.0, stored.x > 1.5), stored.y);
}

fn oct_decode(place: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(place, 1.0 - abs(place.x) - abs(place.y));
    if v.z < 0.0 {
        let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
        v = vec3<f32>((1.0 - abs(v.yx)) * signs, v.z);
    }
    return normalize(v);
}
