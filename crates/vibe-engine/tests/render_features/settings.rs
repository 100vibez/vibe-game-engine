//! Every setting of a feature changes the picture (REQ-RND-029).
//!
//! Each test draws one scene with the defaults of a feature and again with one setting
//! changed. A setting that leaves every pixel as it was has no effect, and fails.

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    Bloom, BloomSettings, ContactShadowSettings, ContactShadows, CsmConfig, FxaaQuality,
    FxaaSettings, LampShadows, Occlusion, OutputSettings, PointLight, QualityTier, Reflections,
    RenderConfig, Smoothing, SpotLight, SsaoSettings, SsrSettings, SunShadows,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

type Change = (&'static str, fn(&mut RenderConfig));

/// A shiny floor, things that stand on it and near each other, a glowing ball, thin bars,
/// a long rail whose shadow runs across the borders between the sun's cascades, and lamps
/// that cast shadows.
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
    let rail = Vec3::new(0.06, 0.06, 25.0);
    scene.cube(Vec3::new(2.2, 0.3, -7.5), rail, matte(0.5, 0.5, 0.5));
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

/// Draws the scene once with `base` and once for each change, and returns the names of the
/// changes that left the picture as it was.
fn without_effect(
    group: &str,
    base: RenderConfig,
    changes: &[Change],
) -> Option<Vec<&'static str>> {
    let scene = scene();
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

/// The settings of the chosen version of each slot. A test that asks for a version that is
/// not chosen is wrong.
fn cascades(c: &mut RenderConfig) -> &mut CsmConfig {
    match &mut c.sun_shadows {
        SunShadows::Cascades(cascades) => cascades,
        SunShadows::None => panic!("the sun casts shadows in this test"),
    }
}

fn contact(c: &mut RenderConfig) -> &mut ContactShadowSettings {
    match &mut c.contact_shadows {
        ContactShadows::ScreenSpace(settings) => settings,
        ContactShadows::None => panic!("contact shadows are on in this test"),
    }
}

fn ssao(c: &mut RenderConfig) -> &mut SsaoSettings {
    match &mut c.occlusion {
        Occlusion::ScreenSpace(settings) => settings,
        Occlusion::Custom(_) | Occlusion::None => {
            panic!("the engine's ambient occlusion is on in this test")
        }
    }
}

fn ssr(c: &mut RenderConfig) -> &mut SsrSettings {
    match &mut c.reflections {
        Reflections::ScreenSpace(settings) => settings,
        Reflections::SkyOnly => panic!("reflections are on in this test"),
    }
}

fn bloom(c: &mut RenderConfig) -> &mut BloomSettings {
    match &mut c.bloom {
        Bloom::Glow(settings) => settings,
        Bloom::None => panic!("bloom is on in this test"),
    }
}

fn fxaa(c: &mut RenderConfig) -> &mut FxaaSettings {
    match &mut c.smoothing {
        Smoothing::Fast(settings) => settings,
        _ => panic!("FXAA is on in this test"),
    }
}

/// The shadows of the sun and of lamps, of the high tier.
fn shadows() -> RenderConfig {
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    config
}

// REQ-RND-029
#[test]
fn every_setting_of_the_sun_shadows_changes_the_picture() {
    let changes: &[Change] = &[
        ("cascade_count", |c| cascades(c).cascade_count = 1),
        ("shadow_distance", |c| {
            cascades(c).shadow_distance = 6.0;
        }),
        ("split_lambda", |c| cascades(c).split_lambda = 0.1),
        ("cascade_resolution", |c| {
            cascades(c).cascade_resolution = 256;
        }),
        ("depth_bias", |c| cascades(c).depth_bias = 0.3),
        ("max_slope", |c| cascades(c).max_slope = 0.2),
        ("blend_enabled", |c| {
            cascades(c).blend_enabled = false;
        }),
        ("edge_taps", |c| cascades(c).edge_taps = 12),
        ("lamp_resolution", |c| {
            c.lamp_shadows = LampShadows::SharedMaps { resolution: 128 };
        }),
    ];
    let same = require_gpu!(without_effect("shadows", shadows(), changes));
    assert!(same.is_empty(), "without effect: {same:?}");

    // The width of the filter counts where the sun does not make the edge.
    let mut square = shadows();
    cascades(&mut square).edge_taps = 0;
    let changes: &[Change] = &[("pcf_kernel_size", |c| {
        cascades(c).pcf_kernel_size = 1;
    })];
    let same = require_gpu!(without_effect("shadows_square", square, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_contact_shadows_changes_the_picture() {
    let base = RenderConfig {
        contact_shadows: ContactShadows::ScreenSpace(ContactShadowSettings::default()),
        ..shadows()
    };
    let changes: &[Change] = &[
        ("max_distance", |c| contact(c).max_distance = 3.0),
        ("thickness", |c| contact(c).thickness = 1.0),
        ("steps", |c| contact(c).steps = 2),
        ("intensity", |c| contact(c).intensity = 1.0),
    ];
    let same = require_gpu!(without_effect("contact", base, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_ambient_occlusion_changes_the_picture() {
    let base = RenderConfig {
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("radius", |c| ssao(c).radius = 2.0),
        ("thickness", |c| ssao(c).thickness = 1.5),
        ("largest_reach", |c| ssao(c).largest_reach = Some(0.02)),
        ("intensity", |c| ssao(c).intensity = 3.0),
        ("slices", |c| ssao(c).slices = 4),
        ("steps", |c| ssao(c).steps = 2),
        ("blur_passes", |c| ssao(c).blur_passes = 0),
        ("half_resolution", |c| ssao(c).half_resolution = false),
    ];
    let same = require_gpu!(without_effect("ssao", base, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_reflections_changes_the_picture() {
    let base = RenderConfig {
        reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("max_distance", |c| ssr(c).max_distance = 1.0),
        ("thickness", |c| ssr(c).thickness = 3.0),
        ("max_steps", |c| ssr(c).max_steps = 4),
        ("refinement_steps", |c| ssr(c).refinement_steps = 0),
        ("half_resolution", |c| {
            let settings = ssr(c);
            settings.half_resolution = !settings.half_resolution;
        }),
        ("roughness_threshold", |c| ssr(c).roughness_threshold = 0.05),
        ("edge_fade_distance", |c| ssr(c).edge_fade_distance = 0.45),
        ("intensity", |c| ssr(c).intensity = 0.2),
        ("cone_borders", |c| ssr(c).cone_borders = false),
    ];
    let same = require_gpu!(without_effect("ssr", base, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_bloom_changes_the_picture() {
    // A threshold, so that the knee has one to soften: by default all light glows.
    let base = RenderConfig {
        bloom: Bloom::Glow(BloomSettings {
            threshold: 0.5,
            ..BloomSettings::default()
        }),
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("threshold", |c| bloom(c).threshold = 0.2),
        ("strength", |c| bloom(c).strength = 100.0),
        ("knee", |c| bloom(c).knee = 0.9),
        ("width", |c| bloom(c).width = 1.0),
        ("edge", |c| bloom(c).edge = 0.0),
    ];
    let same = require_gpu!(without_effect("bloom", base, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_setting_of_fxaa_changes_the_picture() {
    let base = RenderConfig {
        smoothing: Smoothing::Fast(FxaaSettings::default()),
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("quality", |c| fxaa(c).quality = FxaaQuality::Low),
        ("edge_threshold", |c| fxaa(c).edge_threshold = 0.333),
        ("edge_threshold_min", |c| {
            fxaa(c).edge_threshold_min = 0.0312;
        }),
        ("subpixel_quality", |c| fxaa(c).subpixel_quality = 0.0),
    ];
    let same = require_gpu!(without_effect("fxaa", base, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn every_debug_mode_of_reflections_changes_the_picture() {
    let base = RenderConfig {
        reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
        ..Default::default()
    };
    let changes: &[Change] = &[
        ("mask", |c| c.debug.ssr_debug_mode = 1),
        ("hit_place", |c| c.debug.ssr_debug_mode = 2),
        ("hit_confidence", |c| c.debug.ssr_debug_mode = 3),
    ];
    let same = require_gpu!(without_effect("ssr_debug", base, changes));
    assert!(same.is_empty(), "without effect: {same:?}");
}

// REQ-RND-029
#[test]
fn the_format_of_depth_changes_the_picture() {
    // A red floor lies half a millimetre above a grey one. With 32 bits of depth, the red
    // one hides the grey one up to the horizon; with 16 bits, the two fight in the distance.
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 1.5, 6.0), Vec3::new(0.0, 0.0, -20.0));
    scene.sun(sun_light());
    let red = scene.doc.spawn_plane().position(0.0, 0.0005, 0.0);
    red.scale(60.0, 1.0, 60.0)
        .material(matte(0.8, 0.1, 0.1))
        .build();
    let precise = RenderConfig::default();
    let coarse = RenderConfig {
        output: OutputSettings {
            depth_format: wgpu::TextureFormat::Depth16Unorm,
            ..OutputSettings::default()
        },
        ..RenderConfig::default()
    };

    let precise = require_gpu!(scene.shoot("settings_depth_32", &precise, 1));
    let coarse = require_gpu!(scene.shoot("settings_depth_16", &coarse, 1));

    let far = Vec3::new(0.0, 0.0, -20.0);
    let red = precise.color(far);
    assert!(
        red.x > red.y + 0.1,
        "32 bits: the far floor is not red: {red}"
    );
    let changed = coarse.changed_pixels(&precise);
    assert!(
        changed > (WIDTH * HEIGHT / 100) as usize,
        "16 bits of depth change only {changed} pixels"
    );
}

// REQ-RND-029
#[test]
fn a_setting_changed_while_the_game_runs_gives_the_picture_of_a_fresh_start() {
    let scene = scene();
    let start = RenderConfig {
        bloom: Bloom::Glow(BloomSettings::default()),
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        ..Default::default()
    };
    let mut changed = start.clone();
    bloom(&mut changed).strength = 100.0;
    bloom(&mut changed).width = 9.0;
    ssao(&mut changed).radius = 2.0;

    let mut renderer = require_gpu!(scene.renderer(&start));
    let before = scene.shoot_with(&mut renderer, "settings_live_before", 2);
    renderer.set_config(scene.with_light(&changed));
    let after = scene.shoot_with(&mut renderer, "settings_live_after", 2);
    let fresh = scene
        .shoot("settings_live_fresh", &changed, 2)
        .expect("there is a GPU");

    assert_ne!(after.image.as_raw(), before.image.as_raw());
    assert_eq!(after.image.as_raw(), fresh.image.as_raw());

    // Another part of the configuration changes: the settings stay.
    let mut more = changed.clone();
    more.output.exposure = 0.0;
    more.smoothing = Smoothing::Fast(FxaaSettings::default());
    renderer.set_config(scene.with_light(&more));
    let kept = scene.shoot_with(&mut renderer, "settings_live_kept", 2);
    let fresh = scene
        .shoot("settings_live_kept_fresh", &more, 2)
        .expect("there is a GPU");
    assert_eq!(kept.image.as_raw(), fresh.image.as_raw());
}
