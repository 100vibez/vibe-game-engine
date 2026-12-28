// The slot `clear_coat`, version none. No surface has a clear layer over its colour.

/// What the G-buffer says about the coat of a pixel: how much of it there is, and its roughness.
fn coat_of(reflectance: vec4<f32>) -> vec2<f32> {
    return vec2<f32>(0.0);
}

fn coat_begins(surface: Surface) {
}

/// What a coat leaves of light that comes from under it.
fn under_coat(light: vec3<f32>) -> vec3<f32> {
    return light;
}

/// Light of the sun: that of the surface under the coat, with that of the coat.
fn sun_on_coat(light: vec3<f32>, V: vec3<f32>, L: vec3<f32>, radiance: vec3<f32>) -> vec3<f32> {
    return light;
}

fn lamp_on_coat(light: vec3<f32>, V: vec3<f32>, L: vec3<f32>, radiance: vec3<f32>) -> vec3<f32> {
    return light;
}

/// Whether a lamp gives a coat nothing.
fn coat_is_dark(flat_cosine: f32) -> bool {
    return true;
}

/// What the coat mirrors of the surroundings.
fn coat_mirrors(position: vec3<f32>, V: vec3<f32>, occlusion: f32) -> vec3<f32> {
    return vec3<f32>(0.0);
}

/// The part of the mirrored surroundings that the reflections on the screen know better.
fn mirrored_on_screen(base: vec3<f32>, coat: vec3<f32>) -> vec3<f32> {
    return base;
}
