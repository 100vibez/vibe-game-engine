//! Pipeline configuration, stability and debug views.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::RenderPipelineConfig;
use vibe_engine::renderer::{FeatureToggles, PipelineTemplate};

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
        let on = |bit: u32| bits & (1 << bit) != 0;
        let mut config = RenderPipelineConfig::default();
        config.features = FeatureToggles {
            shadows: on(0),
            contact_shadows: on(0),
            ssao: on(1),
            ssr: on(2),
            bloom: on(3),
            // With bloom, which reads the exposure.
            auto_exposure: on(3),
            indirect_light: false,
            taa,
            fxaa,
            gpu_culling: false,
        };
        let name = format!("combination_{fxaa}_{taa}");
        let shot = require_gpu!(scene.shoot(&name, &config, 2));
        let cube = shot.color(Vec3::new(-1.5, 1.0, 1.0));
        assert!(
            cube.x > cube.y + 0.1,
            "{:?} lost the red cube: {cube}",
            config.features
        );
    }
}

#[test]
fn rendering_is_reproducible() {
    let scene = sample_scene();
    let config = RenderPipelineConfig::default();
    let first = require_gpu!(scene.shoot("repeat_a", &config, 1));
    let second = require_gpu!(scene.shoot("repeat_b", &config, 1));
    assert!(first.difference(&second) < 0.0001);
}

#[test]
fn templates_render_the_same_scene() {
    let scene = sample_scene();
    let shoot = |template| {
        let mut config = RenderPipelineConfig {
            template,
            ..Default::default()
        };
        config.features.shadows = true;
        config.features.ssao = true;
        scene.shoot(&format!("template_{template:?}"), &config, 1)
    };
    let forward = require_gpu!(shoot(PipelineTemplate::ForwardPlus));
    for template in [PipelineTemplate::Deferred, PipelineTemplate::Hybrid] {
        let shot = require_gpu!(shoot(template));
        let difference = forward.difference(&shot);
        assert!(difference < 0.002, "{template:?} differs by {difference}");
    }
}

#[test]
fn gpu_culling_does_not_change_the_image() {
    let scene = sample_scene();
    let reference = require_gpu!(scene.shoot("culling_off", &RenderPipelineConfig::default(), 1));
    let mut config = RenderPipelineConfig::default();
    config.features.gpu_culling = true;
    let shot = require_gpu!(scene.shoot("culling_on", &config, 2));
    assert!(reference.difference(&shot) < 0.001);
}

#[test]
fn render_scale_keeps_the_picture() {
    let scene = sample_scene();
    let reference = require_gpu!(scene.shoot("scale_1", &RenderPipelineConfig::default(), 1));
    for scale in [0.5, 2.0] {
        let mut config = RenderPipelineConfig::default();
        config.output.scale = scale;
        let shot = require_gpu!(scene.shoot(&format!("scale_{scale}"), &config, 1));
        let difference = reference.difference(&shot);
        assert!(difference < 0.02, "scale {scale} differs by {difference}");
        assert!(difference > 0.0001, "scale {scale} has no effect");
    }
}
