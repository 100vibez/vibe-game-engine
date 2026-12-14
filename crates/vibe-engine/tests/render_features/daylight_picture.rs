//! A picture of the sky, calibrated by the illuminance that it gives without its sun
//! (REQ-RND-049, ADR-0040).

use crate::common::*;
use crate::daylight::{
    assert_clear_sky_part, floor_under, lit_and_shaded, ALBEDO, ELEVATION_DEGREES, SUN,
};
use vibe_engine::renderer::Skybox;

/// The illuminance that the sky gives a horizontal surface, without its sun: a sixth of what
/// the sun of [`SUN`] lux at 60 degrees gives it, as a clear sky does.
const SKY: f32 = 15_000.0;

/// A picture of a sky whose values are relative, as pictures that are not calibrated have
/// them: 0.4 above the horizon, 0.1 below it, and a sun of 8 by 8 texels of 10⁵ at 60
/// degrees. The sun alone would give a horizontal surface 60 times the light of the rest.
fn write_sky_with_a_sun(name: &str) -> String {
    let (width, height) = (512, 256);
    let picture = image::Rgb32FImage::from_fn(width, height, |x, y| {
        let is_sun = (252..260).contains(&x) && (39..47).contains(&y);
        let value = match (is_sun, y < height / 2) {
            (true, _) => 1e5,
            (false, true) => 0.4,
            (false, false) => 0.1,
        };
        image::Rgb([value; 3])
    });
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    picture.save(&path).expect("save the sky");
    path.to_string_lossy().into_owned()
}

/// REQ-RND-049: a picture with `illuminance` gives a horizontal surface that illuminance
/// without its sun, which the directional light gives. So the floor in the shadow has the
/// luminance that the illuminance gives it, and the sky adds the part that a clear sky adds.
#[test]
fn req_rnd_049_a_picture_of_the_sky_gives_its_illuminance_without_its_sun() {
    let path = write_sky_with_a_sun("sky_with_a_sun.hdr");
    let sky = Skybox::from_picture(path.as_str()).with_illuminance(SKY);
    let scene = floor_under(&sky);
    let (lit, shaded) = require_gpu!(lit_and_shaded(&scene));
    let from_sky = shaded * std::f32::consts::PI / ALBEDO;
    assert!(
        (from_sky / SKY - 1.0).abs() < 0.1,
        "the sky gives {from_sky} lux on the floor, and {SKY} are expected"
    );
    let from_sun = (lit - shaded) * std::f32::consts::PI / ALBEDO;
    let expected = SUN * ELEVATION_DEGREES.to_radians().sin();
    assert!(
        (from_sun / expected - 1.0).abs() < 0.1,
        "the sun gives {from_sun} lux, {expected} are expected: the picture's sun is not cut off"
    );
    assert_clear_sky_part(lit, shaded);
}

/// REQ-RND-049: without `illuminance`, a value of 1 in the picture is 1 cd/m², times
/// `intensity`, as before.
#[test]
fn req_rnd_049_without_an_illuminance_the_values_of_a_picture_are_luminances() {
    let path = write_sky_with_a_sun("sky_with_a_sun_raw.hdr");
    let shaded_with = |sky: Skybox| -> Option<f32> {
        let scene = floor_under(&sky);
        lit_and_shaded(&scene).map(|(_, shaded)| shaded)
    };
    let calibrated = Skybox::from_picture(path.as_str()).with_illuminance(SKY);
    let calibrated = require_gpu!(shaded_with(calibrated));
    // The calibration scales the picture by about 15,000 / (0.4 pi), and keeps its sun out.
    let raw =
        Skybox::from_picture(path.as_str()).with_intensity(SKY / (0.4 * std::f32::consts::PI));
    let raw = require_gpu!(shaded_with(raw));
    assert!(raw > 2.0 * calibrated, "raw {raw}, calibrated {calibrated}");
}
