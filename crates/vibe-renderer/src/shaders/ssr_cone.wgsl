// The cone of a surface's lobe on the screen, for the reflections on the screen
// (REQ-RND-079, REQ-RND-153). Joined before `ssr_raymarch.wgsl`, `ssr_gather.wgsl` and
// `ssr_resolve.wgsl`.

/// How wide the cone of a surface of `roughness` is for each pixel that its ray travels on
/// the screen. Half of a GGX lobe's light has its half vector within `atan(alpha)` of the
/// normal, so the reflected direction is within twice that angle (cone-traced reflections,
/// Uludag 2014).
fn cone_spread(roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    return 2.0 * tan(2.0 * atan(alpha));
}

/// The parts of the cone's width that two blurs take, where a reflection is read through
/// both: the copy of the scene spreads the light at the hit, and the picture of the
/// reflection spreads what the rays around a pixel brought back. One after the other they
/// are as wide as the cone: the squares of the two parts add up to one.
///
/// The rays take nearly all of it. A thing with nothing behind it on the screen, such as a
/// lamp before the sky, is hit by the part of the rays that it fills of the cone, which is
/// the light that the lobe takes from it; whatever the copy of the scene spreads first is
/// spread into rays that hit nothing and is lost. The copy keeps a quarter, so that a
/// light narrower than the distance between two rays is not found by one and missed by the
/// next.
const IN_THE_SCENE: f32 = 0.25;
const IN_THE_RAYS: f32 = 0.96824584;

/// Something nearer to the camera than this part of the way to a ray, or to what the ray hit,
/// is a body before it, such as the pillar of a car before the road (REQ-RND-174).
const MUCH_NEARER: f32 = 0.5;

/// The size of a picture whose pixels are `width` pixels of its first size wide, between
/// two sizes. Below zero where the width is under a pixel.
fn size_as_wide_as(width: f32) -> f32 {
    return log2(max(width, 1e-3));
}
