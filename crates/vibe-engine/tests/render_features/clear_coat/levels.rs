//! The levels of the clear coat, and pictures without one.

use vibe_engine::core::GlobalTransform;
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

/// Criterion 8: the light of a polished metal without a coat stays as it is when a coat comes to
/// an object beside it and goes again, and the other object gets its own light back. The metal
/// mirrors a glowing block that is on the screen.
#[test]
fn req_rnd_152_a_coat_comes_and_goes() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.8, 4.0), Vec3::new(0.0, 0.5, 0.0));
    scene.sun(sun_light());
    let polished = Material {
        roughness: SMOOTH,
        ..coated(0.0)
    };
    let size = Vec3::new(10.0, 1.0, 20.0);
    scene.cube(Vec3::new(-5.0, -0.5, 0.0), size, polished.clone());
    scene.cube(Vec3::new(5.0, -0.5, 0.0), size, polished);
    let glow = glowing(Vec3::ONE, 10.0);
    scene.cube(Vec3::new(0.0, 1.0, -1.0), Vec3::new(3.0, 2.0, 0.5), glow);
    let config = RenderConfig {
        reflections: Reflections::ScreenSpace(QualityTier::High.ssr_settings()),
        ..Default::default()
    };
    let mut renderer = require_gpu!(renderer(&scene, &config));
    let [bare, coated, again] = [0.0, 1.0, 0.0].map(|coat| {
        let world = renderer.world_mut();
        let mut places = world.query::<(&GlobalTransform, &mut Material)>();
        for (place, mut material) in places.iter_mut(world) {
            if place.position().x > 1.0 {
                material.clearcoat = coat;
            }
        }
        // Enough for what the frame before left in the reflections and in the brightness.
        renderer.render_hdr(60).expect("frames should render")
    });
    let mean = |light: &Rgba32FImage, x: f32| {
        let pixels = around(&scene, Vec3::new(x, 0.0, 1.0), 6);
        pixels.iter().map(|p| at(light, *p).x).sum::<f32>() / pixels.len() as f32
    };
    let (left, right) = (-0.5, 0.5);
    assert!(mean(&bare, left) > 5.0, "{} is mirrored", mean(&bare, left));
    let change = |light, x| (mean(light, x) / mean(&bare, x) - 1.0).abs();
    // The reflectance comes from eight bits of the base colour as soon as there was a coat.
    assert!(change(&coated, left) < 0.01, "{}", change(&coated, left));
    assert!(change(&coated, right) > 0.05, "{}", change(&coated, right));
    assert!(change(&again, left) < 0.01, "{}", change(&again, left));
    assert!(change(&again, right) < 0.01, "{}", change(&again, right));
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
