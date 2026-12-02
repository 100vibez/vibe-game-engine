//! Pipeline configuration, stability and debug views.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::settings::DebugVisualization;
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
    let scene = sample_scene();
    for bits in 0..64_u32 {
        let on = |bit: u32| bits & (1 << bit) != 0;
        let mut config = RenderPipelineConfig::default();
        config.features = FeatureToggles {
            shadows: on(0),
            contact_shadows: on(0),
            ssao: on(1),
            ssr: on(2),
            bloom: on(3),
            taa: on(4),
            fxaa: on(5) && !on(4),
            gpu_culling: false,
        };
        let shot = require_gpu!(scene.shoot("combination", &config, 2));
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
    let reference =
        require_gpu!(scene.shoot("template_forward", &RenderPipelineConfig::default(), 1));
    for template in [PipelineTemplate::Deferred, PipelineTemplate::Hybrid] {
        let config = RenderPipelineConfig {
            template,
            ..Default::default()
        };
        let shot = require_gpu!(scene.shoot(&format!("template_{template:?}"), &config, 1));
        let difference = reference.difference(&shot);
        assert!(difference < 0.02, "{template:?} differs by {difference}");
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

#[test]
fn debug_views_show_something_else() {
    let scene = sample_scene();
    let mut base = RenderPipelineConfig::default();
    base.features.shadows = true;
    let reference = require_gpu!(scene.shoot("debug_none", &base, 1));
    let modes = [
        DebugVisualization::ShadowCascades,
        DebugVisualization::ShadowAtlas,
        DebugVisualization::HiZ,
        DebugVisualization::Depth,
        DebugVisualization::Overdraw,
    ];
    let mut broken = Vec::new();
    for mode in modes {
        let mut config = base.clone();
        config.debug.mode = Some(mode);
        let shot = require_gpu!(scene.shoot(&format!("debug_{mode:?}"), &config, 2));
        let first = *shot.image.get_pixel(0, 0);
        let is_flat = shot.image.pixels().all(|p| *p == first);
        if is_flat || reference.difference(&shot) < 0.01 {
            broken.push(mode);
        }
    }
    assert!(broken.is_empty(), "no useful picture for {broken:?}");
}
