// Where the parts of the light in the air are (ADR-0174), for the pass that fills it and every
// shader that reads it.
//
// One 3D texture holds, side by side: the air of the sky (ADR-0072, air_lookup.wgsl) at the
// origin, the volume of the view next to it, and then the patches. Each part is read between the
// middles of its own cells only, so that none reaches into its neighbour. Each shader declares
// `lit_air` at a binding of its own.

// Cells of the volume of the view: columns, rows and slices.
const LIT_AIR_CELLS: vec3<f32> = vec3<f32>(160.0, 90.0, 48.0);
// Cells of a patch, and the patches above each other in the texture.
const LIT_AIR_PATCH_CELLS: vec3<f32> = vec3<f32>(64.0, 64.0, 8.0);
const LIT_AIR_PATCHES_DEEP: u32 = 6u;
// The radius of a patch, against the distance of its lamp. Matches Rust `RADIUS`.
const LIT_AIR_PATCH_RADIUS: f32 = 0.08;

// The air close to one lamp, in cells finer than those of the volume. Matches Rust `Patch`.
struct AirPatch {
    // The part of the picture that it covers: the lowest place (xy) and the highest (zw)
    place: vec4<f32>,
    // The distance from the eye where it begins (x) and its length (y), in metres; its share of
    // the light near the lamp (z); the number of the lamp (w)
    reach: vec4<f32>,
}

// Matches Rust `LitAirUniform`.
struct LitAir {
    // 1 when there is light in the air (x); the range of the volume in metres (y); the number of
    // patches (z)
    state: vec4<f32>,
    // Size of the air of the sky at the origin of the texture (xyz)
    sky_air: vec4<f32>,
    patches: array<AirPatch, 16>,
    // For each of the first 256 lamps the number of its patch plus one, or 0; four in a u32
    patch_of_lamp: array<vec4<u32>, 16>,
    // The box in which the air takes its light from a grid of probes that follows the view (xyz):
    // nothing at its lowest and highest place, all of it from the length of the fade inside
    around_low: vec4<f32>,
    around_high: vec4<f32>,
    around_fade: vec4<f32>,
}

/// The texel of the texture where the patch `index` begins.
fn lit_air_patch_origin(index: u32) -> vec3<f32> {
    let across = f32(index / LIT_AIR_PATCHES_DEEP);
    let deep = f32(index % LIT_AIR_PATCHES_DEEP);
    let first = lit_air.sky_air.x + LIT_AIR_CELLS.x;
    return vec3<f32>(first + across * LIT_AIR_PATCH_CELLS.x, 0.0, deep * LIT_AIR_PATCH_CELLS.z);
}
