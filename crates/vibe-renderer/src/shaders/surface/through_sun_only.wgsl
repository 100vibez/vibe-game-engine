// The slot `light_through`, version directional: the sun and the other directional lights
// pass through a thin surface, and nothing else does. Written with the GPU of a phone in
// mind: it reads no texture. Joined with through_sun.wgsl.

/// The cosine at which a lamp lights the far side of the surface: none does.
fn lamp_passes(cosine: f32, flat_cosine: f32) -> f32 {
    return 0.0;
}

/// What the surface passes of the light of a lamp that arrives on its far side.
fn lamp_through(arriving: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0);
}

/// Light of the sky on the far side of a surface with the normal `N`.
fn sky_behind(N: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0);
}

/// Light of the surroundings behind the surface, of which the surface leaves `open`.
fn around_through(behind: vec3<f32>, open: f32) -> vec3<f32> {
    return vec3<f32>(0.0);
}
