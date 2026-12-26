// The disc of the sun, as the sky shows it and as it glows beside the picture.

// The angle from the middle of the sun to its edge, seen from the earth: 0.2666 degrees.
const SUN_RADIUS: f32 = 0.004653;
// Not more than the picture can hold.
const MAX_LIGHT: f32 = 65504.0;

/// The light of the disc at a place from its middle (0) to its rim (1), for a sun that gives
/// `illuminance`. Its edge is darker than its middle: the linear law of limb darkening,
/// 1 - u (1 - mu), with u = 0.6 for visible light.
fn sun_radiance(edge: f32, illuminance: f32) -> f32 {
    let solid_angle = 3.14159265 * SUN_RADIUS * SUN_RADIUS;
    let mu = sqrt(max(1.0 - edge * edge, 0.0));
    // The average of mu over the disc is 2/3, so that of the law is 1 - u / 3 = 0.8.
    let darkening = (1.0 - 0.6 * (1.0 - mu)) / 0.8;
    return illuminance / solid_angle * darkening;
}
