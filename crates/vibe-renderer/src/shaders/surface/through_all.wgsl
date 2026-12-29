// The slot `light_through`, version all: the lamps and the light of the surroundings pass
// through a thin surface as the directional lights do. Joined with through_sun.wgsl.

/// The cosine at which a lamp lights the far side of the surface, or 0 for a lamp in front of
/// it and for a surface that passes no light. `cosine` and `flat_cosine` are those of the
/// lamp with the normal and with the flat normal: a normal map can turn a surface away from a
/// lamp that is in front of it.
fn lamp_passes(cosine: f32, flat_cosine: f32) -> f32 {
    if flat_cosine >= 0.0 || all(light_passing <= vec3<f32>(0.0)) {
        return 0.0;
    }
    return max(-cosine, 0.0);
}

/// What the surface passes of the light of a lamp that arrives on its far side, with its
/// shadow and its cosine.
fn lamp_through(arriving: vec3<f32>) -> vec3<f32> {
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
