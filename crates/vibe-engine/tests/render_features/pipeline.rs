//! Pipeline configuration, stability and debug views.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    AutoExposure, Bloom, BloomSettings, ContactShadows, DirectionalLight, Exposure, FxaaSettings,
    IndirectLight, LampShadows, Material, Occlusion, QualityTier, Reflections, RenderConfig,
    Smoothing, SunShadows, Surface, Tonemapping, Transparent,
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

// REQ-RND-029, criterion 2: the frame that a game gets without saying anything draws the scene.
#[test]
fn the_default_frame_draws_the_scene() {
    let mut scene = sample_scene();
    let shot = require_gpu!(scene
        .sky()
        .shoot("default_frame", &RenderConfig::default(), 1));
    let cube = shot.color(Vec3::new(-1.5, 1.0, 1.0));
    assert!(cube.x > cube.y + 0.1, "the red cube: {cube}");
}

type Version = (&'static str, fn(&mut RenderConfig));

/// Every version of every slot that is not "none", each set on its own in the default frame.
const VERSIONS: [Version; 15] = [
    ("sun_cascades", |c| {
        c.sun_shadows = SunShadows::of(QualityTier::High);
    }),
    ("lamp_maps", |c| {
        c.lamp_shadows = LampShadows::of(QualityTier::High);
    }),
    ("probes", |c| c.indirect_light = IndirectLight::Probes),
    ("forward", |c| c.surface = Surface::Forward),
    ("occlusion", |c| {
        c.occlusion = Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings());
    }),
    ("contact", |c| {
        c.sun_shadows = SunShadows::of(QualityTier::High);
        c.contact_shadows = ContactShadows::ScreenSpace(Default::default());
    }),
    ("reflections", |c| {
        c.reflections = Reflections::ScreenSpace(QualityTier::Medium.ssr_settings());
    }),
    ("no_transparent", |c| c.transparent = Transparent::None),
    ("temporal", |c| c.smoothing = Smoothing::Temporal),
    ("fast", |c| {
        c.smoothing = Smoothing::Fast(FxaaSettings::default());
    }),
    ("adapting", |c| {
        c.exposure = Exposure::Adapting(AutoExposure::default());
    }),
    ("glow", |c| c.bloom = Bloom::Glow(BloomSettings::default())),
    ("reinhard", |c| c.tonemapping = Tonemapping::Reinhard),
    ("filmic", |c| c.tonemapping = Tonemapping::Filmic),
    ("agx", |c| c.tonemapping = Tonemapping::AgX),
];

// REQ-RND-029, criterion 4: each version of a slot is drawn by the same picture test as the
// others of its slot. The red cube stays red with every one; the tests of each feature check
// what the version itself does.
#[test]
fn every_version_of_every_slot_draws_the_scene() {
    let scene = sample_scene();
    for (name, set) in VERSIONS {
        let mut config = RenderConfig::default();
        set(&mut config);
        let shot = require_gpu!(scene.shoot(&format!("version_{name}"), &config, 2));
        let cube = shot.color(Vec3::new(-1.5, 1.0, 1.0));
        assert!(cube.x > cube.y + 0.1, "{name} lost the red cube: {cube}");
    }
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

// The direction to the camera turns fast over a triangle that reaches far beyond the picture.
#[test]
fn forward_and_deferred_light_a_large_floor_alike() {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.9, 5.6), Vec3::new(0.0, 0.3, 1.0));
    let floor = Material {
        base_color: Vec3::splat(0.3).extend(1.0),
        // A whole step of the 8 bits in which the deferred form keeps it: half a step more or
        // less at 0.3 changes a highlight by 2.6 %.
        roughness: 0.4,
        ..Default::default()
    };
    scene.cube(Vec3::NEG_Y, Vec3::new(300.0, 2.0, 300.0), floor);
    // The sun stands before the camera, so its highlight is on the floor.
    scene.sun(DirectionalLight::new(Vec3::new(0.0, -0.6, 1.0), Vec3::ONE).with_intensity(3.0));
    let light = |surface| {
        let config = RenderConfig {
            surface,
            ..Default::default()
        };
        crate::surface_looks::light(&scene, &config)
    };
    let forward = require_gpu!(light(Surface::Forward));
    let deferred = require_gpu!(light(Surface::Deferred));
    let mut furthest = 0.0_f32;
    for (one, other) in forward.pixels().zip(deferred.pixels()) {
        let (one, other) = (one.0[1], other.0[1]);
        furthest = furthest.max((one - other).abs() / other.max(0.01));
    }
    println!("furthest apart: {furthest}");
    assert!(
        furthest < 0.02,
        "a pixel differs by {furthest} of its light"
    );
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
