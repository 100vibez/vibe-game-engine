// The slot `looks`, version none. Every surface is lit as its material and the lights say.

/// No pixel has a look, and the number of the G-buffer is the occlusion of the material.
fn look_of(packed: f32) -> u32 {
    return 0u;
}

fn occlusion_of(packed: f32) -> f32 {
    return packed;
}

/// How far the normal turns to the next pixel, which only a look asks.
fn turn_across_of(normal: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0);
}

fn turn_down_of(normal: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0);
}

fn look_begins(surface: Surface) {
}

/// No surface stands for more air than its distance says (REQ-RND-160).
fn look_air() -> vec3<f32> {
    return vec3<f32>(0.0);
}

fn look_air_away() -> vec3<f32> {
    return vec3<f32>(0.0);
}

/// Light of a directional light, of which `reach` arrives.
fn sun_lit(
    N: vec3<f32>,
    V: vec3<f32>,
    L: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>,
    reach: f32,
    first: bool,
) -> vec3<f32> {
    return calculate_brdf(N, V, L, radiance, albedo, metallic, roughness, F0) * reach;
}

/// Whether a lamp is behind the surface. A normal map can face the lamp even when the surface
/// faces away.
fn lamp_is_behind(cosine: f32, flat_cosine: f32) -> bool {
    return cosine <= 0.0 || flat_cosine <= 0.0;
}

/// Light of a lamp, of which `reach` arrives.
fn lamp_lit(
    N: vec3<f32>,
    V: vec3<f32>,
    L: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    F0: vec3<f32>,
    reach: f32,
) -> vec3<f32> {
    return calculate_brdf(N, V, L, radiance * reach, albedo, metallic, roughness, F0);
}

/// Bounced and ambient light as the look colours it.
fn shaded(light: vec3<f32>) -> vec3<f32> {
    return light;
}
