//! Pipeline configuration, stability and debug views.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    AutoExposure, Bloom, BloomSettings, ContactShadows, Exposure, FxaaSettings, Occlusion,
    QualityTier, Reflections, RenderConfig, Smoothing, Surface,
};

fn sample_scene() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(3.0, 4.0, 9.0), Vec3::ZERO);
    scene.sun(sun_light().with_shadows(true));
    scene.cube(
        Vec3::new(-1.5, 1.0, 0.0),
        Vec3::splat(2.0),
        matte(0.8, 0.2, 0.2),
    );
    scene.sphere(Vec3::new(1.5, 1.0, 0.0), 2.0, mirror(Vec3::ONE));
    scene
}

#[test]
fn every_feature_combination_renders() {
    check_feature_combinations(false, false);
}

#[test]
fn every_feature_combination_renders_with_fxaa() {
    check_feature_combinations(true, false);
}

#[test]
fn every_feature_combination_renders_with_taa() {
    check_feature_combinations(false, true);
}

/// Draws the scene with all combinations of the other effects. Split by the kind
/// of anti-aliasing, so that the slowest tests run side by side.
fn check_feature_combinations(fxaa: bool, taa: bool) {
    let scene = sample_scene();
    for bits in 0..16_u32 {
        let config = combination(bits, fxaa, taa);
        let name = format!("combination_{fxaa}_{taa}");
        let shot = require_gpu!(scene.shoot(&name, &config, 2));
        let cube = shot.color(Vec3::new(-1.5, 1.0, 1.0));
        assert!(
            cube.x > cube.y + 0.1,
            "{config:?} lost the red cube: {cube}"
        );
    }
}

/// The effects whose bits are set in `bits`: shadows and contact shadows, ambient
/// occlusion, reflections, and bloom with the exposure that adapts.
fn combination(bits: u32, fxaa: bool, taa: bool) -> RenderConfig {
    let on = |bit: u32| bits & (1 << bit) != 0;
    let mut config = RenderConfig::default();
    if on(0) {
        cast_shadows(&mut config);
        config.contact_shadows = ContactShadows::ScreenSpace(Default::default());
    }
    if on(1) {
        config.occlusion = Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings());
    }
    if on(2) {
        config.reflections = Reflections::ScreenSpace(QualityTier::Medium.ssr_settings());
    }
    if on(3) {
        config.bloom = Bloom::Glow(BloomSettings::default());
        // With bloom, which reads the exposure.
        config.exposure = Exposure::Adapting(AutoExposure::default());
    }
    if taa {
        config.smoothing = Smoothing::Temporal;
    } else if fxaa {
        config.smoothing = Smoothing::Fast(FxaaSettings::default());
    }
    config
}

#[test]
fn rendering_is_reproducible() {
    let scene = sample_scene();
    let config = RenderConfig::default();
    let first = require_gpu!(scene.shoot("repeat_a", &config, 1));
    let second = require_gpu!(scene.shoot("repeat_b", &config, 1));
    assert!(first.difference(&second) < 0.0001);
}

#[test]
fn templates_render_the_same_scene() {
    let scene = sample_scene();
    let shoot = |surface| {
        let mut config = RenderConfig {
            surface,
            occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
            ..Default::default()
        };
        cast_shadows(&mut config);
        scene.shoot(&format!("template_{surface:?}"), &config, 1)
    };
    let forward = require_gpu!(shoot(Surface::Forward));
    let deferred = require_gpu!(shoot(Surface::Deferred));
    let difference = forward.difference(&deferred);
    assert!(difference < 0.002, "deferred differs by {difference}");
}

#[test]
fn render_scale_keeps_the_picture() {
    let scene = sample_scene();
    let reference = require_gpu!(scene.shoot("scale_1", &RenderConfig::default(), 1));
    for scale in [0.5, 2.0] {
        let mut config = RenderConfig::default();
        config.output.scale = scale;
        let shot = require_gpu!(scene.shoot(&format!("scale_{scale}"), &config, 1));
        let difference = reference.difference(&shot);
        assert!(difference < 0.02, "scale {scale} differs by {difference}");
        assert!(difference > 0.0001, "scale {scale} has no effect");
    }
}
