// The cone of a surface's lobe on the screen, for the reflections on the screen
// (REQ-RND-079, REQ-RND-153). Joined before `ssr_gather.wgsl` and `ssr_resolve.wgsl`.

/// How wide the cone of a surface of `roughness` is for each pixel that its ray travels on
/// the screen. Half of a GGX lobe's light has its half vector within `atan(alpha)` of the
/// normal, so the reflected direction is within twice that angle (cone-traced reflections,
/// Uludag 2014).
fn cone_spread(roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    return 2.0 * tan(2.0 * atan(alpha));
}

/// The part of the cone's width that each of two blurs takes, where a reflection is read
/// through both: the copy of the scene spreads the light at the hit, and the picture of the
/// reflection spreads what the rays around a pixel brought back. Two blurs of this width
/// after each other are as wide as the cone (the squares of the widths add up).
const HALF_OF_THE_CONE: f32 = 0.70710678;

/// The size of a picture whose pixels are `width` pixels of its first size wide, between
/// two sizes. Below zero where the width is under a pixel.
fn size_as_wide_as(width: f32) -> f32 {
    return log2(max(width, 1e-3));
}
