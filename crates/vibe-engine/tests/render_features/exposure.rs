//! Automatic exposure.

use crate::common::*;
use vibe_engine::ecs::With;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{
    AutoExposure, Bloom, BloomSettings, DirectionalLight, Exposure, RenderConfig,
};
use vibe_engine::scene::SceneBuilderExt;

fn config(auto: bool) -> RenderConfig {
    let mut config = RenderConfig::default();
    if auto {
        config.exposure = Exposure::Adapting(AutoExposure::default());
    }
    // Only the sun gives light, so that its brightness is that of the scene.
    config.debug.uniform_sky = Some(0.0);
    config
}

const PLACE: Vec3 = Vec3::new(0.0, 0.0, 2.0);

/// A floor and a cube in the sun, seen from above.
fn scene(sun: f32) -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 6.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(sun));
    scene.cube(Vec3::ZERO, Vec3::ONE, matte(0.2, 0.2, 0.2));
    let ambient = vibe_engine::renderer::AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    };
    let ambient = scene.doc.spawn("Dark").component("AmbientLight", &ambient);
    let _ = ambient.build();
    scene
}

// REQ-RND-023
#[test]
fn dark_and_bright_scenes_look_alike_with_automatic_exposure() {
    let shoot = |auto: bool, sun: f32| {
        let shot = scene(sun).shoot(&format!("exposure_{auto}_{sun}"), &config(auto), 1);
        shot.map(|shot| shot.luma(PLACE))
    };
    let dark = require_gpu!(shoot(false, 0.2));
    let bright = shoot(false, 40.0).expect("there is a GPU");
    assert!(dark < 0.2 && bright > 0.8, "{dark} and {bright} without");
    let dark = shoot(true, 0.2).expect("there is a GPU");
    let bright = shoot(true, 40.0).expect("there is a GPU");
    assert!((dark - bright).abs() < 0.02, "{dark} and {bright} with");
    assert!(
        (0.3..0.7).contains(&dark),
        "{dark} is too dark or too bright"
    );
}

// REQ-RND-023
#[test]
fn a_small_lamp_does_not_darken_the_picture() {
    let plain = scene(1.0);
    let mut with_lamp = scene(1.0);
    with_lamp.sphere(Vec3::new(-2.0, 0.5, 0.0), 0.6, glowing(Vec3::ONE, 1000.0));
    let plain = require_gpu!(plain.shoot("exposure_no_lamp", &config(true), 1));
    let lamp = with_lamp.shoot("exposure_lamp", &config(true), 1);
    let (plain, lamp) = (plain.luma(PLACE), lamp.expect("there is a GPU").luma(PLACE));
    assert!((plain - lamp).abs() < 0.02, "{plain} became {lamp}");
}

// REQ-RND-023
#[test]
fn exposure_follows_the_light_after_a_moment_and_keeps_its_limits() {
    let scene = scene(1.0);
    let mut config = config(true);
    config.exposure = Exposure::Adapting(AutoExposure {
        highest: 5.0,
        // Faster than the default, so that fewer frames are enough.
        speed_to_bright: 12.0,
        speed_to_dark: 12.0,
        ..AutoExposure::default()
    });
    let mut renderer = require_gpu!(scene.renderer(&config));
    let mut look = |sun: Option<f32>, frames: u32| {
        if let Some(sun) = sun {
            let world = renderer.world_mut();
            let mut query = world.query_filtered::<&mut DirectionalLight, With<DirectionalLight>>();
            for mut light in query.iter_mut(world) {
                light.intensity = sun;
            }
        }
        let shot = scene.shoot_with(&mut renderer, "exposure_follows", frames);
        shot.luma(PLACE)
    };
    let start = look(None, 2);
    let blinded = look(Some(16.0), 1);
    assert!(blinded > start + 0.2, "{start} became {blinded} at once");
    let used_to_it = look(None, 30);
    assert!(
        (used_to_it - start).abs() < 0.03,
        "{start} became {used_to_it} after 30 frames"
    );
    // This needs more than 5 stops.
    let night = look(Some(0.001), 60);
    assert!(night < start - 0.2, "night is as bright as day: {night}");
}

// REQ-RND-023
#[test]
fn what_glows_depends_on_the_exposure() {
    // A sphere of brightness 10 in a bright scene is not special, and in a dark one it is.
    let halo = |sun: f32, bloom: bool| {
        let mut scene = scene(sun);
        let mut glow = glowing(Vec3::ONE, 10.0);
        glow.base_color = Vec4::new(0.0, 0.0, 0.0, 1.0);
        scene.sphere(Vec3::new(0.0, 1.5, 0.0), 1.0, glow);
        let mut config = config(true);
        if bloom {
            config.bloom = Bloom::Glow(BloomSettings::default());
        }
        let shot = scene.shoot(&format!("exposure_bloom_{sun}_{bloom}"), &config, 1)?;
        Some(shot.luma(Vec3::new(0.8, 1.5, 0.0)))
    };
    let gain = |sun: f32| Some(halo(sun, true)? - halo(sun, false)?);
    let dark = require_gpu!(gain(0.2));
    let bright = gain(60.0).expect("there is a GPU");
    assert!(
        dark > bright + 0.02,
        "the glow is {dark} in the dark and {bright} in the light"
    );
}

/// The EV100 that a light meter shows for a luminance in cd/m², with its usual calibration of
/// K = 12.5 at ISO 100.
fn metered(luminance: f32) -> f32 {
    (luminance * 100.0 / 12.5).log2()
}

// REQ-RND-023
#[test]
fn req_rnd_023_the_exposure_is_that_of_a_light_meter() {
    let shoot = |luminance: f32, auto: bool| {
        let mut wall = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        wall.cube(
            Vec3::ZERO,
            Vec3::new(40.0, 40.0, 1.0),
            glowing(Vec3::ONE, luminance),
        );
        // By itself, the automatic exposure starts from a camera that is set for something else.
        wall.exposed(if auto { 13.0 } else { metered(luminance) });
        let name = format!("exposure_meter_{auto}_{luminance}");
        let shot = wall.shoot(&name, &config(auto), 1);
        shot.map(|shot| shot.luma(Vec3::new(0.0, 0.0, 0.5)))
    };
    // A wall in the shade, and one in the sun.
    for luminance in [1500.0, 10_000.0] {
        let by_hand = require_gpu!(shoot(luminance, false));
        let auto = shoot(luminance, true).expect("there is a GPU");
        // A bin of the histogram is 0.22 stops wide, which is 0.03 here.
        assert!(
            (by_hand - auto).abs() < 0.02,
            "{luminance} cd/m²: {by_hand} with the EV100 of a light meter, {auto} by itself"
        );
    }
}
