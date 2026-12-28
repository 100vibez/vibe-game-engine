// The slot `light_through`, version directional: the sun and the other directional lights
// pass through a thin surface, and nothing else does. Written with the GPU of a phone in
// mind: it reads no texture. Joined with through_sun.wgsl.

/// Light of the lamps behind the surface.
fn lamps_through(surface: Surface) -> vec3<f32> {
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
