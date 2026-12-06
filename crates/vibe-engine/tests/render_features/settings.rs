//! Every setting of a feature changes the picture (REQ-RND-029).
//!
//! Each test draws one scene with the defaults of a feature and again with one setting
//! changed. A setting that leaves every pixel as it was has no effect, and fails.

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    FeatureToggles, FxaaQuality, PointLight, RenderPipelineConfig, SpotLight,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

type Change = (&'static str, fn(&mut RenderPipelineConfig));

/// A shiny floor, things that stand on it and near each other, a glowing ball, thin bars,
/// and lamps that cast shadows.
fn scene() -> TestScene {
    let mut scene = TestScene::new(Vec3::new(1.5, 2.5, 7.0), Vec3::new(0.0, 0.6, 0.0));
    let floor = scene.doc.spawn_plane().scale(60.0, 1.0, 60.0);
    let mut shiny = mirror(Vec3::splat(0.6));
    shiny.roughness = 0.15;
    floor.material(shiny).build();
    scene.sun(sun_light().with_shadows(true));
    scene.cube(Vec3::new(-1.5, 0.5, 0.0), Vec3::ONE, matte(0.8, 0.2, 0.2));
    scene.cube(Vec3::new(-0.45, 0.5, 0.0), Vec3::ONE, matte(0.8, 0.8, 0.8));
    scene.cube(
        Vec3::new(0.0, 1.5, -1.5),
        Vec3::new(6.0, 3.0, 0.3),
        matte(0.7, 0.7, 0.7),
    );
    scene.sphere(Vec3::new(1.2, 0.5, 0.5), 1.0, matte(0.2, 0.5, 0.9));
    scene.sphere(
        Vec3::new(2.4, 0.4, 1.5),
        0.6,
        glowing(Vec3::new(1.0, 0.7, 0.3), 12.0),
    );
    for i in 0..6 {
        let x = -2.5 + i as f32 * 0.25;
        let bar = Vec3::new(0.04, 1.6, 0.04);
        scene.cube(Vec3::new(x, 0.8, 2.0), bar, matte(0.02, 0.02, 0.02));
    }
    let lamp = PointLight::new(Vec3::new(1.0, 0.9, 0.7), 10.0)
        .with_intensity(25.0)
        .with_shadows(true);
    let place = scene.doc.spawn("Lamp").position(-2.5, 2.0, 2.5);
    place.component("PointLight", &lamp).build();
    let spot = SpotLight::new(Vec3::NEG_Y, Vec3::new(0.6, 0.8, 1.0), 12.0, 0.6)
        .with_intensity(40.0)
        .with_shadows(true);
    let place = scene.doc.spawn("Spot").position(1.5, 4.0, 1.0);
    place.component("SpotLight", &spot).build();
    scene
}

/// Draws the scene once with `features` and once for each change, and returns the names of
/// the changes that left the picture as it was.
fn without_effect(
    group: &str,
    features: FeatureToggles,
    changes: &[Change],
) -> Option<Vec<&'static str>> {
    let scene = scene();
    let base = RenderPipelineConfig {
        features,
        ..Default::default()
    };
    let before = scene.shoot(&format!("settings_{group}"), &base, 2)?;
    let mut same = Vec::new();
    for (name, change) in changes {
        let mut config = base.clone();
        change(&mut config);
        assert_ne!(config, base, "{name} is not a change");
        let after = scene.shoot(&format!("settings_{group}_{name}"), &config, 2)?;
        if after.image.as_raw() == before.image.as_raw() {
            same.push(*name);
        }
    }
    Some(same)
}

// REQ-RND-029
#[test]
fn every_setting_of_the_sun_shadows_changes_the_picture() {
    let features = FeatureToggles {
        shadows: true,
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("cascade_count", |c| c.shadows.cascades.cascade_count = 1),
        ("shadow_distance", |c| {
            c.shadows.cascades.shadow_distance = 6.0;
        }),
        ("split_lambda", |c| c.shadows.cascades.split_lambda = 0.1),
        ("cascade_resolution", |c| {
            c.shadows.cascades.cascade_resolution = 256;
        }),
        ("depth_bias", |c| c.shadows.cascades.depth_bias = 0.3),
        ("max_slope", |c| c.shadows.cascades.max_slope = 0.2),
        ("blend_enabled", |c| {
            c.shadows.cascades.blend_enabled = false;
        }),
        ("pcf_kernel_size", |c| {
            c.shadows.cascades.pcf_kernel_size = 1;
        }),
        ("lamp_resolution", |c| c.shadows.lamp_resolution = 128),
    ];
    let same = require_gpu!(without_effect("shadows", features, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_contact_shadows_changes_the_picture() {
    let features = FeatureToggles {
        shadows: true,
        contact_shadows: true,
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("max_distance", |c| c.shadows.contact.max_distance = 3.0),
        ("thickness", |c| c.shadows.contact.thickness = 1.0),
        ("steps", |c| c.shadows.contact.steps = 2),
        ("intensity", |c| c.shadows.contact.intensity = 1.0),
    ];
    let same = require_gpu!(without_effect("contact", features, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_ambient_occlusion_changes_the_picture() {
    let features = FeatureToggles {
        ssao: true,
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("radius", |c| c.ssao.radius = 2.0),
        ("thickness", |c| c.ssao.thickness = 1.5),
        ("intensity", |c| c.ssao.intensity = 3.0),
        ("slices", |c| c.ssao.slices = 4),
        ("steps", |c| c.ssao.steps = 2),
        ("blur_passes", |c| c.ssao.blur_passes = 0),
        ("half_resolution", |c| c.ssao.half_resolution = false),
    ];
    let same = require_gpu!(without_effect("ssao", features, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_reflections_changes_the_picture() {
    let features = FeatureToggles {
        ssr: true,
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("max_distance", |c| c.ssr.max_distance = 1.0),
        ("thickness", |c| c.ssr.thickness = 3.0),
        ("max_steps", |c| c.ssr.max_steps = 4),
        ("refinement_steps", |c| c.ssr.refinement_steps = 0),
        ("half_resolution", |c| {
            c.ssr.half_resolution = !c.ssr.half_resolution;
        }),
        ("roughness_threshold", |c| c.ssr.roughness_threshold = 0.05),
        ("edge_fade_distance", |c| c.ssr.edge_fade_distance = 0.45),
        ("intensity", |c| c.ssr.intensity = 0.2),
    ];
    let same = require_gpu!(without_effect("ssr", features, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_bloom_changes_the_picture() {
    let features = FeatureToggles {
        bloom: true,
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("threshold", |c| c.bloom.threshold = 0.2),
        ("intensity", |c| c.bloom.intensity = 1.0),
        ("knee", |c| c.bloom.knee = 0.9),
        ("mip_levels", |c| c.bloom.mip_levels = 2),
    ];
    let same = require_gpu!(without_effect("bloom", features, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_fxaa_changes_the_picture() {
    let features = FeatureToggles {
        fxaa: true,
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("quality", |c| c.fxaa.quality = FxaaQuality::Low),
        ("edge_threshold", |c| c.fxaa.edge_threshold = 0.333),
        ("edge_threshold_min", |c| c.fxaa.edge_threshold_min = 0.0312),
        ("subpixel_quality", |c| c.fxaa.subpixel_quality = 0.0),
    ];
    let same = require_gpu!(without_effect("fxaa", features, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn a_setting_changed_while_the_game_runs_gives_the_picture_of_a_fresh_start() {
    let scene = scene();
    let mut start = RenderPipelineConfig::default();
    start.features.bloom = true;
    start.features.ssao = true;
    let mut changed = start.clone();
    changed.bloom.intensity = 1.0;
    changed.ssao.radius = 2.0;

    let mut renderer = require_gpu!(scene.renderer(&start));
    let before = scene.shoot_with(&mut renderer, "settings_live_before", 2);
    renderer.set_config(changed.clone());
    let after = scene.shoot_with(&mut renderer, "settings_live_after", 2);
    let fresh = scene
        .shoot("settings_live_fresh", &changed, 2)
        .expect("there is a GPU");

    assert_ne!(after.image.as_raw(), before.image.as_raw());
    assert_eq!(after.image.as_raw(), fresh.image.as_raw());

    // Another part of the configuration changes: the settings stay.
    let mut more = changed.clone();
    more.output.exposure = 0.0;
    more.features.fxaa = true;
    renderer.set_config(more.clone());
    let kept = scene.shoot_with(&mut renderer, "settings_live_kept", 2);
    let fresh = scene
        .shoot("settings_live_kept_fresh", &more, 2)
        .expect("there is a GPU");
    assert_eq!(kept.image.as_raw(), fresh.image.as_raw());
}
