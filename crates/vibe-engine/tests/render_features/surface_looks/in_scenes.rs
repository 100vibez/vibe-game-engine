//! REQ-RND-144, criteria 5 to 8 and 10: bands with shadows, lamps and the rest of the frame.

use super::*;
use crate::common::{cast_shadows, require_gpu};
use vibe_engine::renderer::{LocalExposure, PointLight, Smoothing};

const TWO_EDGES: [(f32, f32); 2] = [(0.0, 0.02), (0.5, 0.02)];
/// The middle of the shadow of the pole on the ground.
const IN_SHADOW: Vec3 = Vec3::new(-0.5, 0.0, -0.3);

/// A pole on the ground under a sun that casts shadows, seen from above. The ground has the
/// look, if one is given.
pub fn pole_scene(look: Option<SurfaceLook>) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(-0.5, 4.0, 1.2), IN_SHADOW);
    scene.sun(sun_light().with_shadows(true));
    let ground = matte(0.5, 0.5, 0.5);
    let ground = if look.is_some() {
        banded(ground)
    } else {
        ground
    };
    let plane = scene.doc.spawn_plane().scale(60.0, 1.0, 60.0);
    plane.material(ground).build();
    let pole = matte(0.5, 0.5, 0.5);
    scene.cube(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.2, 2.0, 0.2), pole);
    add_looks(&mut scene, look.into_iter().collect());
    scene
}

/// The configuration with the shadows of the sun.
pub fn with_shadows() -> RenderConfig {
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    config
}

/// The pixel of a point of a scene in a picture of [`SIZE`].
pub fn pixel_of(scene: &TestScene, point: Vec3) -> (u32, u32) {
    scene.pixel(point, SIZE.0, SIZE.1)
}

/// The row of pixels across the shadow of the pole: from the ground in the sun on the left
/// to the middle of the shadow.
fn across_the_shadow(scene: &TestScene, light: &Rgba32FImage) -> Vec<[f32; 3]> {
    let (start, y) = pixel_of(scene, IN_SHADOW - Vec3::X * 0.5);
    let (end, _) = pixel_of(scene, IN_SHADOW);
    let colour = |x| {
        let p = light.get_pixel(x, y).0;
        [p[0], p[1], p[2]]
    };
    (start..=end).map(colour).collect()
}

/// How many pixels the border of the shadow takes, from a tenth to nine tenths of the way
/// from the light of the sun to the shadow.
fn border_width(row: &[[f32; 3]]) -> usize {
    let (lit, dark) = (row[0][1], row[row.len() - 1][1]);
    let way = |colour: &&[f32; 3]| (lit - colour[1]) / (lit - dark);
    row.iter().filter(|c| way(c) > 0.1 && way(c) < 0.9).count()
}

/// Criterion 6: the border of a cast shadow never shows the middle band, and is `cast_soft`
/// of the width without the look.
#[test]
fn req_rnd_144_the_border_of_a_cast_shadow_has_no_middle_band() {
    // A red middle band would show in the border.
    let mut look = look(&TWO_EDGES);
    look.tints = vec![Vec3::ONE, Vec3::new(1.0, 0.2, 0.2), Vec3::ONE];
    let (banded, plain) = (pole_scene(Some(look)), pole_scene(None));
    let with = require_gpu!(light(&banded, &with_shadows()));
    let without = light(&plain, &with_shadows()).expect("there is a GPU");
    let row = across_the_shadow(&banded, &with);
    for [red, green, _] in &row {
        assert!(
            (red - green).abs() <= 0.02 * green,
            "red {red}, green {green}"
        );
    }
    let (before, after) = (
        border_width(&across_the_shadow(&plain, &without)),
        border_width(&row),
    );
    eprintln!("border {before} pixels without the look, {after} with it");
    assert!((after as f32 - 0.25 * before as f32).abs() <= 1.0);
}

/// Two balls side by side: the right one has the look, if `looks`.
fn two_balls(looks: bool) -> TestScene {
    let mut scene = TestScene::new(EYE, Vec3::ZERO);
    scene.sun(sun_light());
    let grey = matte(0.5, 0.5, 0.5);
    add_ball(&mut scene, Vec3::new(-0.7, 0.0, 0.0), grey.clone());
    if looks {
        add_ball(&mut scene, Vec3::new(0.7, 0.0, 0.0), banded(grey));
        let mut look = look(&TWO_EDGES);
        (look.shade, look.cast) = (Vec3::new(0.6, 0.7, 1.2), Vec3::new(1.2, 0.7, 0.6));
        add_looks(&mut scene, vec![look]);
    } else {
        add_ball(&mut scene, Vec3::new(0.7, 0.0, 0.0), grey);
    }
    scene
}

/// Criterion 7, and REQ-RND-147, criterion 5: a thing without a look beside one with a look is
/// lit as in a scene without looks, to the last bit.
#[test]
fn req_rnd_144_a_thing_without_a_look_is_lit_as_before() {
    let (with, without) = (two_balls(true), two_balls(false));
    let looks = require_gpu!(light(&with, &RenderConfig::default()));
    let none = light(&without, &RenderConfig::default()).expect("there is a GPU");
    let plain = cosines(&Rays::of(&with), Vec3::new(-0.7, 0.0, 0.0), towards_sun());
    let changed = |(pixel, _): &&((u32, u32), f32)| {
        looks.get_pixel(pixel.0, pixel.1) != none.get_pixel(pixel.0, pixel.1)
    };
    assert_eq!(plain.iter().filter(changed).count(), 0, "pixels changed");
    let other = cosines(&Rays::of(&with), Vec3::new(0.7, 0.0, 0.0), towards_sun());
    assert!(other.iter().filter(changed).count() > other.len() / 2);
}

/// Criterion 5: at rest and smoothed over time, the bands do not flicker. The outline of the
/// ball against the background is left out: it changes by 7 to 8 of 255, with a look or
/// without.
#[test]
fn req_rnd_144_the_bands_are_at_rest_when_smoothed_over_time() {
    let scene = ball_scene(EYE, &TWO_EDGES);
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..Default::default()
    };
    let mut renderer = require_gpu!(renderer(&scene, &config));
    let first = renderer.render(100).expect("a frame should render");
    let rays = Rays::of(&scene);
    let mut ball = cosines(&rays, Vec3::ZERO, towards_sun());
    ball.retain(|(pixel, _)| rays.facing(*pixel, Vec3::ZERO) > 0.3);
    let mut largest = 0;
    for _ in 0..20 {
        let next = renderer.render(1).expect("a frame should render");
        for ((x, y), _) in &ball {
            let (a, b) = (first.get_pixel(*x, *y).0, next.get_pixel(*x, *y).0);
            largest = largest.max((0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0));
        }
    }
    assert!(
        largest <= 1,
        "a pixel of the ball changed by {largest} of 255"
    );
}

/// Criterion 8: on the screen, neighbouring bands differ by at least 20 of 255, also with
/// local exposure.
#[test]
fn req_rnd_144_the_bands_stay_apart_after_the_tone_curve() {
    let scene = ball_scene(EYE, &TWO_EDGES);
    let ball = cosines(&Rays::of(&scene), Vec3::ZERO, towards_sun());
    let local = RenderConfig {
        local_exposure: LocalExposure::BilateralGrid(Default::default()),
        ..Default::default()
    };
    for config in [RenderConfig::default(), local] {
        let mut renderer = require_gpu!(renderer(&scene, &config));
        let picture = renderer.render(2).expect("a frame should render");
        let band = |low: f32, high: f32| {
            let inside = ball
                .iter()
                .filter(|(_, c)| *c > low + 0.05 && *c < high - 0.05);
            median(
                inside
                    .map(|((x, y), _)| f32::from(picture.get_pixel(*x, *y).0[1]))
                    .collect(),
            )
        };
        let values = [band(-1.0, 0.0), band(0.0, 0.5), band(0.5, 1.0)];
        eprintln!("bands on the screen: {values:?}");
        assert!(values[1] - values[0] >= 20.0 && values[2] - values[1] >= 20.0);
    }
}

/// A lamp two metres above the ground, without other light.
fn lamp_scene(look: Option<SurfaceLook>) -> (TestScene, RenderConfig) {
    let mut scene = TestScene::new(Vec3::new(0.0, 9.0, 6.0), Vec3::ZERO);
    let ground = matte(0.5, 0.5, 0.5);
    let ground = if look.is_some() {
        banded(ground)
    } else {
        ground
    };
    let plane = scene.doc.spawn_plane().scale(60.0, 1.0, 60.0);
    plane.material(ground).build();
    let lamp = PointLight::new(Vec3::ONE, 30.0).with_intensity(50.0);
    let entity = scene.doc.spawn("Lamp").position(0.0, 2.0, 0.0);
    entity.component("PointLight", &lamp).build();
    add_looks(&mut scene, look.into_iter().collect());
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    (scene, config)
}

/// Criterion 10: a lamp lights a banded ground in bands by its own cosine, and its light
/// falls with distance as without the look.
#[test]
fn req_rnd_144_a_lamp_lights_in_bands_and_falls_smoothly_with_distance() {
    // The band ends where the cosine is one half: 3.46 m from the point below the lamp.
    let (banded, config) = lamp_scene(Some(look(&[(0.5, 0.02)])));
    let (plain, _) = lamp_scene(None);
    let with = require_gpu!(light(&banded, &config));
    let without = light(&plain, &config).expect("there is a GPU");
    let at = |light: &Rgba32FImage, x: f32| value(light, pixel_of(&banded, Vec3::X * x));
    // In the band the look gives the light of the lamp without the cosine, so what it adds
    // to the light without the look, divided by 1 - cosine, is the light of the lamp: it
    // falls with the square of the distance.
    let lamp = |x: f32| {
        let distance_squared = 4.0 + x * x;
        let cosine = 2.0 / distance_squared.sqrt();
        (at(&with, x) - at(&without, x)) / (1.0 - cosine) * distance_squared
    };
    let first = lamp(1.0);
    assert!(first > 0.0, "the look adds light in its band");
    for tenth in 10..=30 {
        let here = lamp(0.1 * tenth as f32);
        assert!(
            (here - first).abs() <= 0.03 * first,
            "{here} and not {first}"
        );
    }
    assert!(
        at(&with, 3.2) > 5.0 * at(&with, 3.8),
        "the band ends at 3.46 m"
    );
    let ((from, y), (to, _)) = (
        pixel_of(&banded, Vec3::X * 0.2),
        pixel_of(&banded, Vec3::X * 3.0),
    );
    for x in from..to {
        let (here, next) = (value(&with, (x, y)), value(&with, (x + 1, y)));
        assert!(
            (here - next).abs() <= 0.02 * here,
            "a step from {here} to {next}"
        );
    }
}
