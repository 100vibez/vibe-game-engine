// The slot `light_through`, version none. No light passes through a surface: a thin
// material is lit like any other (REQ-RND-154).

/// The share of the light that the surface passes to its far side.
fn passing(surface: Surface) -> vec3<f32> {
    return vec3<f32>(0.0);
}

/// Light of the directional lights behind the surface, of which `sun` arrives from the first.
fn sun_through(surface: Surface, sun: f32) -> vec3<f32> {
    return vec3<f32>(0.0);
}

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
