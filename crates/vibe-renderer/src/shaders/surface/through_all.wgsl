// The slot `light_through`, version all: the lamps and the light of the surroundings pass
// through a thin surface as the directional lights do. Joined with through_sun.wgsl.

/// Light of the lamps behind the surface, each with its shadow.
fn lamps_through(surface: Surface) -> vec3<f32> {
    if all(light_passing <= vec3<f32>(0.0)) {
        return vec3<f32>(0.0);
    }
    var arriving = vec3<f32>(0.0);
    let list = lamps_near(surface.position);
    for (var i = 0u; i < list.y; i = i + 1u) {
        let lamp_index = lamp_lists[list.x + i];
        let lamp = lamps[lamp_index];
        let light_vec = lamp.position.xyz - surface.position;
        let distance = length(light_vec);
        if distance > lamp.position.w {
            continue;
        }
        let L = light_vec / max(distance, 1e-5);
        let cosine = -dot(surface.normal, L);
        if cosine <= 0.0 || dot(surface.flat_normal, L) >= 0.0 {
            continue;
        }
        let cone = spot_light_falloff(-L, lamp.direction.xyz, lamp.cone.x, lamp.cone.y);
        if cone <= 0.0 {
            continue;
        }
        let radiance = lamp.color.rgb * cone * point_light_attenuation(distance, lamp.position.w);
        let far_side = -surface.flat_normal;
        let reach = lamp_reaches(lamp, lamp_index, surface.pixel, surface.position, far_side, light_vec);
        arriving += radiance * reach * cosine;
    }
    return light_passing * energy.entered * arriving / PI;
}

/// Light of the sky on the far side of a surface with the normal `N`. Only a surface that
/// passes light reads it.
fn sky_behind(N: vec3<f32>) -> vec3<f32> {
    if all(light_passing <= vec3<f32>(0.0)) {
        return vec3<f32>(0.0);
    }
    return sample_irradiance_level(-N);
}

/// Light of the surroundings behind the surface, of which the surface leaves `open`.
fn around_through(behind: vec3<f32>, open: f32) -> vec3<f32> {
    return light_passing * (lighting.ambient_color.xyz + energy.entered * behind) * open;
}
