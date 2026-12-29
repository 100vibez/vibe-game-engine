// The slot `light_through`, the part that every version but none has: the light of the sun
// and of the other directional lights that a thin surface passes to its far side
// (REQ-RND-154, ADR-0225). A leaf between the camera and the sun is lit by it.
//
// The surface spreads what passes evenly, so the light counts with the cosine on the far
// side, as it does on the near side. Nothing is scattered inside the surface, and it has no
// thickness.

/// The share of the light that the surface passes to its far side. A metal passes none.
fn passing(surface: Surface) -> vec3<f32> {
    return surface.through * (1.0 - surface.metallic);
}

/// Light of the directional lights behind the surface, of which `sun` arrives from the first.
///
/// `sun` is the shadow map at the surface, which is the same for both of its sides. The
/// contact shadows of the screen are not asked: their ray would start inside the surface.
fn sun_through(surface: Surface, sun: f32) -> vec3<f32> {
    if all(light_passing <= vec3<f32>(0.0)) {
        return vec3<f32>(0.0);
    }
    var arriving = vec3<f32>(0.0);
    let count = min(lighting.num_directional, MAX_DIRECTIONAL_LIGHTS);
    for (var i = 0u; i < count; i = i + 1u) {
        let light = lighting.directional_lights[i];
        let L = normalize(-light.direction.xyz);
        // A normal map can turn a surface away from a light that is in front of it.
        if dot(surface.flat_normal, L) >= 0.0 {
            continue;
        }
        let cosine = max(-dot(surface.normal, L), 0.0);
        arriving += light.color.xyz * cosine * select(1.0, sun, i == 0u);
    }
    return light_passing * energy.entered * arriving / PI;
}
