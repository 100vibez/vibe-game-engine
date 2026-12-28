//! What the coat mirrors, and what it leaves for the surface under it.

use vibe_engine::renderer::{ClearCoat, QualityTier, Reflections, Surface};

use super::*;

/// A ball of a white material under a coat.
fn white_ball(metallic: f32, coat: f32, roughness: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 4.0), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE).with_intensity(0.0));
    let material = Material {
        base_color: Vec4::ONE,
        metallic,
        roughness: 0.5,
        clearcoat: coat,
        clearcoat_roughness: roughness,
        ..Default::default()
    };
    scene.sphere(Vec3::ZERO, 2.0, material);
    scene
}

/// Criterion 5: under an even sky, a white surface with a coat gives back no more light than
/// the sky gives, and a white metal all of it.
#[test]
fn req_rnd_152_a_coat_takes_from_the_surface_what_it_reflects() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let config = RenderConfig {
            surface,
            ..Default::default()
        };
        for (metallic, coat, roughness) in [
            (1.0, 1.0, 0.05),
            (1.0, 0.5, 0.4),
            (0.0, 1.0, 0.05),
            (0.0, 1.0, 1.0),
        ] {
            let scene = white_ball(metallic, coat, roughness);
            let light = require_gpu!(light(&scene, &config, 1.0));
            let brightest = light.pixels().flat_map(|p| [p[0], p[1], p[2]]);
            let brightest = brightest.fold(0.0_f32, f32::max);
            let middle = at(&light, (SIZE.0 / 2, SIZE.1 / 2));
            let case = format!("{surface:?}, metal {metallic}, coat {coat} of {roughness}");
            assert!(brightest <= 1.01, "{case}: {brightest} from a sky of 1");
            assert!(
                middle.min_element() > 0.95,
                "{case}: {middle} in the middle"
            );
        }
    }
}

/// Criterion 5: a black surface shows the sky in its coat alone, as faintly as glass does.
#[test]
fn req_rnd_152_the_coat_mirrors_the_sky() {
    let black = |coat| Material {
        base_color: Vec4::new(0.0, 0.0, 0.0, 1.0),
        roughness: 1.0,
        ..coated(coat)
    };
    let config = RenderConfig::default();
    let draw = |coat| light(&under_lamp_off(black(coat)), &config, 1.0);
    let (with, without) = (require_gpu!(draw(1.0)), draw(0.0).expect("there is a GPU"));
    let middle = (SIZE.0 / 2, SIZE.1 / 2);
    let (with, without) = (at(&with, middle).x, at(&without, middle).x);
    assert!(without < 0.005, "the black metal gives {without}");
    assert!((with - 0.04).abs() < 0.005, "the coat mirrors {with} of 1");
}

/// The plate with no light but the sky.
fn under_lamp_off(material: Material) -> TestScene {
    let mut scene = plate(material);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    scene
}

/// A rough dark floor under a coat, with a glowing block on it, seen where the floor mirrors
/// the block.
fn mirrored_block(coat: f32, clear_coat: ClearCoat) -> Option<f32> {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.5, 4.0), Vec3::new(0.0, 0.5, 0.0));
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let floor = Material {
        clearcoat: coat,
        clearcoat_roughness: SMOOTH,
        ..matte(0.02, 0.02, 0.02)
    };
    scene.cube(Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 1.0, 20.0), floor);
    let glow = glowing(Vec3::ONE, 10.0);
    scene.cube(Vec3::new(0.0, 1.0, -1.0), Vec3::new(3.0, 2.0, 0.5), glow);
    let config = RenderConfig {
        reflections: Reflections::ScreenSpace(QualityTier::High.ssr_settings()),
        clear_coat,
        ..Default::default()
    };
    let light = light(&scene, &config, 0.0)?;
    let pixels = around(&scene, Vec3::new(0.0, 0.0, 1.0), 10);
    Some(pixels.iter().map(|p| at(&light, *p).x).sum::<f32>() / pixels.len() as f32)
}

/// Criterion 6: the reflections on the screen serve the coat. The rough floor under it shows
/// no block, and the coat a sharp one. On the lowest level it mirrors the sky alone.
#[test]
fn req_rnd_152_reflections_on_the_screen_serve_the_coat() {
    let bare = require_gpu!(mirrored_block(0.0, ClearCoat::Layer));
    let shown = |level| mirrored_block(1.0, level).expect("there is a GPU");
    let (layer, lowest, none) = (
        shown(ClearCoat::Layer),
        shown(ClearCoat::SunAndSky),
        shown(ClearCoat::None),
    );
    // The camera sees the place at 63 degrees from the normal, where the coat reflects 9 %.
    assert!(
        layer - bare > 0.5 && layer - bare < 1.2,
        "a block of 10 is mirrored as {layer}, and {bare} without a coat"
    );
    assert!((lowest - bare).abs() < 0.05, "{lowest} on the lowest level");
    assert!((none - bare).abs() < 0.01, "{none} without the slot");
}
