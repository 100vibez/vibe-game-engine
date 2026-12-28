//! The levels of the clear coat, and pictures without one.

use vibe_engine::renderer::{ClearCoat, QualityTier, Reflections, Surface};

use super::*;

/// How much brighter the middle of the narrow highlight is than the metal without a coat.
fn peak(scene_of: fn(Material) -> TestScene, clear_coat: ClearCoat) -> Option<f32> {
    let config = RenderConfig {
        clear_coat,
        ..Default::default()
    };
    let scene = scene_of(coated(1.0));
    let with = light(&scene, &config, 0.0)?;
    let bare = light(&scene_of(coated(0.0)), &config, 0.0)?;
    let near = around(&scene, MIDDLE, 3);
    let brightest = |light| near.iter().map(|p| at(light, *p).y).fold(0.0, f32::max);
    Some(brightest(&with) / brightest(&bare))
}

/// Criterion 7: at the lowest level the sun has its highlight in the coat and a lamp has not.
/// Without the slot nothing has.
#[test]
fn req_rnd_152_the_lowest_level_has_the_highlight_of_the_sun_alone() {
    assert!(require_gpu!(peak(under_sun, ClearCoat::Layer)) > 10.0);
    let peak = |scene_of, level| peak(scene_of, level).expect("there is a GPU");
    assert!(peak(under_lamp, ClearCoat::Layer) > 10.0);
    assert!(peak(under_sun, ClearCoat::SunAndSky) > 10.0);
    let lamp = peak(under_lamp, ClearCoat::SunAndSky);
    assert!((lamp - 1.0).abs() < 0.01, "a lamp gives {lamp}");
    for scene_of in [under_sun, under_lamp] {
        let none = peak(scene_of, ClearCoat::None);
        assert!((none - 1.0).abs() < 1e-3, "without the slot: {none}");
    }
}

/// Criterion 8: a coat of zero changes no bit of a picture, whatever its roughness, and
/// neither does the level of the clear coat in a scene without one.
#[test]
fn req_rnd_152_a_coat_of_zero_changes_nothing() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let draw = |roughness: f32, clear_coat| {
            let material = Material {
                clearcoat_roughness: roughness,
                ..coated(0.0)
            };
            let config = RenderConfig {
                surface,
                clear_coat,
                reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
                ..Default::default()
            };
            light(&under_sun(material), &config, 0.5)
        };
        let plain = require_gpu!(draw(0.0, ClearCoat::None));
        for (roughness, level) in [
            (0.0, ClearCoat::Layer),
            (1.0, ClearCoat::Layer),
            (1.0, ClearCoat::SunAndSky),
        ] {
            let same = draw(roughness, level).is_some_and(|light| light == plain);
            assert!(same, "{surface:?}, {level:?}, roughness {roughness}");
        }
    }
}

/// Criterion 8: a coated object in the picture leaves the others as they are.
#[test]
fn req_rnd_152_a_surface_beside_a_coated_one_keeps_its_light() {
    let left = Vec3::new(-1.0, 0.0, 0.0);
    let draw = |coat| {
        let mut scene = TestScene::new(EYE, Vec3::ZERO);
        scene.sun(sun_light());
        scene.sphere(left, 1.0, coated(0.0));
        scene.sphere(-left, 1.0, coated(coat));
        light(&scene, &RenderConfig::default(), 0.5)
    };
    let (without, with) = (require_gpu!(draw(0.0)), draw(1.0).expect("there is a GPU"));
    let half = |light: &Rgba32FImage| -> Vec<[f32; 4]> {
        let pixels = light.enumerate_pixels();
        let left = pixels.filter(|(x, ..)| *x < SIZE.0 / 2);
        left.map(|(.., pixel)| pixel.0).collect()
    };
    assert!(half(&with) == half(&without), "the ball without a coat");
    assert!(with != without, "the coated ball is drawn with its coat");
}
