// Directions on a sphere, stored as places on a square. Joined to every shader that needs it.

/// Unfolds a sphere to a square from -1 to 1 (octahedral map, Cigolle et al. 2014).
fn oct_encode(direction: vec3<f32>) -> vec2<f32> {
    let v = direction / (abs(direction.x) + abs(direction.y) + abs(direction.z));
    let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
    return select((1.0 - abs(v.yx)) * signs, v.xy, v.z >= 0.0);
}

fn oct_decode(place: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(place, 1.0 - abs(place.x) - abs(place.y));
    if v.z < 0.0 {
        let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
        v = vec3<f32>((1.0 - abs(v.yx)) * signs, v.z);
    }
    return normalize(v);
}
