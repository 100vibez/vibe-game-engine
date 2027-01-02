// The slot `clear_coat`, version layer: a clear layer over the colour, as the paint of a car or
// varnished wood has (REQ-RND-152, ADR-0223). It is no metal, has a refractive index of 1.5
// and a roughness of its own, and is smooth over what lies under it: it takes the normal
// without the normal map. What it reflects does not reach the surface below.
//
// `COAT_BY_LAMPS` and `COAT_ON_SCREEN` stand before this file (`SurfaceShader::coat_parts`).

// How much of a coat the surface has, and the roughness of it.
var<private> coat: vec2<f32>;
// Part of evenly bright surroundings that the coat reflects to the camera.
var<private> coat_reflected: f32;

/// What the G-buffer says about the coat of a pixel: how much of it there is, and its roughness.
fn coat_of(reflectance: vec4<f32>) -> vec2<f32> {
    return reflectance.yz;
}

fn coat_begins(surface: Surface) {
    coat = vec2<f32>(surface.coat.x, clamp(surface.coat.y, MIN_ROUGHNESS, 1.0));
    coat_reflected = 0.0;
    if coat.x <= 0.0 {
        return;
    }
    let cosine = max(dot(surface.flat_normal, surface.viewer), 1e-4);
    // Only some pixels have a coat, so the table is read without derivatives.
    let table = textureSampleLevel(brdf_lut, brdf_lut_sampler, vec2<f32>(cosine, coat.y), 0.0).rg;
    coat_reflected = coat.x * (DIELECTRIC_F0 * table.x + table.y);
}

/// What the coat leaves of light that comes from under it.
fn under_coat(light: vec3<f32>) -> vec3<f32> {
    return light * (1.0 - coat_reflected);
}

/// Light of one light: what the coat lets through to the surface and back, and its own sharp
/// highlight, which has the colour of the light.
fn light_on_coat(light: vec3<f32>, V: vec3<f32>, L: vec3<f32>, radiance: vec3<f32>) -> vec3<f32> {
    let H = normalize(V + L);
    let fresnel = coat.x * fresnel_schlick(dot(H, V), vec3<f32>(DIELECTRIC_F0)).x;
    let below = light * (1.0 - fresnel);
    let NdotL = dot(flat_normal, L);
    if NdotL <= 0.0 {
        return below;
    }
    let NdotV = max(dot(flat_normal, V), 1e-4);
    let lobe = distribution_ggx(flat_normal, H, coat.y) * visibility_smith(NdotV, NdotL, coat.y);
    return below + radiance * (lobe * fresnel * NdotL);
}

/// Light of the sun: that of the surface under the coat, with that of the coat.
fn sun_on_coat(light: vec3<f32>, V: vec3<f32>, L: vec3<f32>, radiance: vec3<f32>) -> vec3<f32> {
    if coat.x <= 0.0 {
        return light;
    }
    return light_on_coat(light, V, L, radiance);
}

/// The same for a lamp. On the lowest level lamps light the surface alone.
fn lamp_on_coat(light: vec3<f32>, V: vec3<f32>, L: vec3<f32>, radiance: vec3<f32>) -> vec3<f32> {
    if !COAT_BY_LAMPS || coat.x <= 0.0 {
        return light;
    }
    return light_on_coat(light, V, L, radiance);
}

/// Whether a lamp gives the coat nothing. A normal map can turn the surface away from a lamp
/// that the coat over it still faces.
fn coat_is_dark(flat_cosine: f32) -> bool {
    return !COAT_BY_LAMPS || coat.x <= 0.0 || flat_cosine <= 0.0;
}

/// What the coat mirrors of the surroundings: the reflection probes, and the sky where they
/// leave it open, as far as the coat sees it.
fn coat_mirrors(position: vec3<f32>, V: vec3<f32>, occlusion: f32) -> vec3<f32> {
    if coat.x <= 0.0 {
        return vec3<f32>(0.0);
    }
    let reflected = compute_reflection_direction(V, flat_normal);
    let local = light_from_reflection_probes(position, reflected, coat.y);
    var sky = vec3<f32>(0.0);
    if local.a < 1.0 {
        let seen = sky_seen_by_coat(position, reflected, coat.y);
        sky = sample_prefiltered(reflected, coat.y) * seen;
    }
    let left = min(occlusion, bodies_leave(position, flat_normal, V, coat.y).y);
    return (local.rgb + sky * (1.0 - local.a)) * (coat_reflected * left);
}

/// The part of the mirrored surroundings that the reflections on the screen know better: that
/// of the coat, where a pixel has one.
fn mirrored_on_screen(base: vec3<f32>, coat_mirrored: vec3<f32>) -> vec3<f32> {
    return select(base, coat_mirrored, COAT_ON_SCREEN && coat.x > 0.0);
}
