//! SSAO, SSR, bloom, anti-aliasing and tone mapping.

use crate::common::*;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{
    Bloom, BloomSettings, FxaaSettings, Occlusion, QualityTier, Reflections, Smoothing, Tonemapping,
};
use vibe_engine::renderer::{Material, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

fn off() -> RenderConfig {
    RenderConfig::default()
}

/// Reflections on the screen with the settings of `tier`, and nothing else.
fn reflections(tier: QualityTier) -> RenderConfig {
    RenderConfig {
        reflections: Reflections::ScreenSpace(tier.ssr_settings()),
        ..off()
    }
}

fn corner_scene() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 1.5, 2.0), Vec3::new(0.0, 0.0, -0.5));
    scene.cube(
        Vec3::new(0.0, 2.0, -1.5),
        Vec3::new(12.0, 4.0, 1.0),
        matte(0.5, 0.5, 0.5),
    );
    scene
}

#[test]
fn ssao_darkens_corners_but_not_open_floor() {
    let scene = corner_scene();
    // A sky with the same light everywhere, as in `ambient_occlusion.rs`: occlusion darkens
    // the light of the sky only, and the sky that follows the sun gives a sixth of its light.
    let mut off = off();
    off.debug.uniform_sky = Some(1.0);
    let without = require_gpu!(scene.shoot("ssao_off", &off, 1));
    let on = RenderConfig {
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        ..off
    };
    let with = require_gpu!(scene.shoot("ssao_on", &on, 1));
    let corner = Vec3::new(0.0, 0.0, -0.95);
    let open = Vec3::new(0.0, 0.0, 0.3);
    let corner_drop = without.luma(corner) - with.luma(corner);
    let open_drop = without.luma(open) - with.luma(open);
    assert!(corner_drop > 0.03, "corner is not darker: {corner_drop}");
    assert!(open_drop.abs() < 0.015, "open floor changed by {open_drop}");
}

/// A mirror floor with a glowing red cube standing behind it.
fn mirror_scene(floor: Vec3) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 2.5, 8.0), Vec3::ZERO);
    scene
        .doc
        .spawn_plane()
        .scale(20.0, 1.0, 20.0)
        .material(mirror(floor))
        .build();
    scene.cube(
        Vec3::new(0.0, 1.5, -2.0),
        Vec3::splat(2.0),
        glowing(Vec3::new(1.0, 0.05, 0.05), 1.0),
    );
    scene
}

/// Where the floor shows the cube's centre, found by mirroring the cube.
const REFLECTION: Vec3 = Vec3::new(0.0, 0.0, 1.4);

#[test]
fn ssr_reflects_objects_at_every_quality() {
    let scene = mirror_scene(Vec3::ONE);
    let without = require_gpu!(scene.shoot("ssr_off", &off(), 1));
    for tier in [
        QualityTier::Low,
        QualityTier::Medium,
        QualityTier::High,
        QualityTier::Ultra,
    ] {
        let on = reflections(tier);
        let with = require_gpu!(scene.shoot(&format!("ssr_{tier:?}"), &on, 1));
        let color = with.color(REFLECTION);
        let cube = with.color(Vec3::new(0.0, 1.5, -1.0));
        let error = (color - cube).length();
        assert!(error < 0.15, "{tier:?}: {color} does not match {cube}");
        let open = Vec3::new(5.0, 0.0, 1.0);
        let change = (with.color(open) - without.color(open)).length();
        assert!(change < 0.03, "{tier:?}: empty floor changed by {change}");
    }
}

#[test]
fn reflections_reach_the_edge_of_a_mirror_with_one_ray_for_four_pixels() {
    // The lower half of the sphere mirrors a dark floor, and the sky is bright.
    let mut scene = TestScene::new(Vec3::new(0.0, 2.5, 5.0), Vec3::new(0.0, 1.0, 0.0));
    let floor = scene.doc.spawn_plane().scale(60.0, 1.0, 60.0);
    floor.material(matte(0.02, 0.02, 0.02)).build();
    scene.sphere(Vec3::new(0.0, 1.2, 0.0), 2.0, mirror(Vec3::ONE));
    let shoot = |tier: QualityTier| {
        let config = RenderConfig {
            smoothing: Smoothing::Temporal,
            ..reflections(tier)
        };
        scene.shoot(&format!("ssr_edges_{tier:?}"), &config, 32)
    };
    let coarse = require_gpu!(shoot(QualityTier::Medium));
    let every_pixel = shoot(QualityTier::Ultra).expect("there is a GPU");
    let pixels = coarse.image.pixels().zip(every_pixel.image.pixels());
    let wrong = pixels.filter(|(a, b)| a.0[1].abs_diff(b.0[1]) > 24).count();
    assert!(wrong < 150, "{wrong} pixels differ from one ray for each");
}

#[test]
fn ssr_is_tinted_by_metal_colour() {
    let mut scene = mirror_scene(Vec3::new(0.05, 0.05, 1.0));
    scene.cube(
        Vec3::new(0.0, 1.5, -1.9),
        Vec3::splat(2.0),
        glowing(Vec3::ONE, 1.0),
    );
    let on = reflections(QualityTier::Medium);
    let color = require_gpu!(scene.shoot("ssr_tint", &on, 1)).color(REFLECTION);
    assert!(
        color.z > color.x + 0.2,
        "white object in blue metal looks like {color}"
    );
}

#[test]
fn ssr_is_weak_on_matte_plastic() {
    let mut scene = TestScene::new(Vec3::new(0.0, 6.0, 5.0), Vec3::ZERO);
    let plastic = Material {
        roughness: 0.2,
        ..matte(0.2, 0.2, 0.2)
    };
    scene
        .doc
        .spawn_plane()
        .scale(20.0, 1.0, 20.0)
        .material(plastic)
        .build();
    scene.cube(
        Vec3::new(0.0, 1.5, -2.0),
        Vec3::splat(2.0),
        glowing(Vec3::X, 1.0),
    );
    let without = require_gpu!(scene.shoot("ssr_plastic_off", &off(), 1));
    let on = reflections(QualityTier::Medium);
    let with = require_gpu!(scene.shoot("ssr_plastic_on", &on, 1));
    // Plastic reflects about 4-10% of the light at this angle.
    let change = (0..9)
        .map(|i| Vec3::new(0.0, 0.0, -0.8 + 0.25 * i as f32))
        .map(|p| (with.color(p) - without.color(p)).length())
        .fold(0.0, f32::max);
    assert!(change < 0.25, "plastic reflects like a mirror: {change}");
}

#[test]
fn bloom_spreads_light_around_bright_objects() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 6.0), Vec3::ZERO);
    scene.cube(
        Vec3::new(0.0, 0.0, -2.0),
        Vec3::new(20.0, 20.0, 0.5),
        matte(0.02, 0.02, 0.02),
    );
    scene.sphere(Vec3::ZERO, 1.0, glowing(Vec3::ONE, 10.0));
    let without = require_gpu!(scene.shoot("bloom_off", &off(), 1));
    let on = RenderConfig {
        bloom: Bloom::Glow(BloomSettings::default()),
        ..off()
    };
    let with = require_gpu!(scene.shoot("bloom_on", &on, 1));
    let halo = Vec3::new(0.75, 0.0, 0.0);
    let gain = with.luma(halo) - without.luma(halo);
    assert!(gain > 0.04, "no glow next to a very bright sphere: {gain}");
}

/// Counts pixels that are neither black nor white. In a black and white scene
/// those only appear where an edge has been smoothed.
pub fn blended_pixels(shot: &Shot) -> usize {
    // The sky is visible at the sides, so only look at the middle.
    let columns = WIDTH / 4..WIDTH * 3 / 4;
    shot.image
        .enumerate_pixels()
        .filter(|(x, _, p)| columns.contains(x) && (64..200).contains(&p.0[1]))
        .count()
}

/// A white bar in front of a black wall, `place` to the side.
pub fn edge_scene(place: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(1.5, 2.0, 6.0), Vec3::ZERO);
    scene.cube(
        Vec3::new(0.0, 0.0, -3.0),
        Vec3::new(30.0, 30.0, 0.5),
        matte(0.0, 0.0, 0.0),
    );
    scene
        .doc
        .spawn("Bar")
        .position(place, 0.0, 0.0)
        .rotation_degrees(0.0, 0.0, 12.0)
        .scale(1.0, 4.0, 0.2)
        .mesh_cube()
        .material(glowing(Vec3::ONE, 1.0))
        .build();
    scene
}

#[test]
fn fxaa_softens_edges() {
    let scene = edge_scene(0.0);
    let without = require_gpu!(scene.shoot("fxaa_off", &off(), 1));
    let on = RenderConfig {
        smoothing: Smoothing::Fast(FxaaSettings::default()),
        ..off()
    };
    let with = require_gpu!(scene.shoot("fxaa_on", &on, 1));
    let (before, after) = (blended_pixels(&without), blended_pixels(&with));
    assert!(before < 20, "scene is not black and white: {before}");
    assert!(after > 100, "only {after} blended pixels along the edges");
}

/// A cube that glows in a colour, in the middle of the picture.
fn glow_with(curve: Tonemapping, color: Vec3, intensity: f32) -> Option<Vec3> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 4.0), Vec3::ZERO);
    scene.cube(Vec3::ZERO, Vec3::splat(2.0), glowing(color, intensity));
    let mut config = off();
    config.tonemapping = curve;
    config.debug.uniform_sky = Some(0.0);
    let shot = scene.shoot(&format!("curve_{curve:?}_{intensity}"), &config, 1)?;
    Some(shot.color(Vec3::new(0.0, 0.0, 1.0)))
}

#[test]
fn agx_keeps_the_hue_of_bright_colours() {
    let blue = Vec3::new(0.02, 0.1, 1.0);
    let dim = require_gpu!(glow_with(Tonemapping::AgX, blue, 0.5));
    assert!(dim.z > 2.0 * dim.x.max(0.1), "blue is {dim}");
    let bright = glow_with(Tonemapping::AgX, blue, 200.0).expect("there is a GPU");
    assert!(bright.min_element() > 0.7, "a glaring blue is {bright}");
    // Middle grey stays in the middle, and grey stays grey.
    let grey = glow_with(Tonemapping::AgX, Vec3::ONE, 0.18).expect("there is a GPU");
    let spread = grey.max_element() - grey.min_element();
    assert!((0.4..0.55).contains(&grey.y), "middle grey is {grey}");
    assert!(spread < 0.02, "grey has a tint: {grey}");
}

#[test]
fn tone_mapping_keeps_detail_in_bright_areas() {
    let shoot = |intensity: f32| {
        let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 4.0), Vec3::ZERO);
        scene.cube(Vec3::ZERO, Vec3::splat(2.0), glowing(Vec3::ONE, intensity));
        scene.shoot(&format!("tonemap_{intensity}"), &off(), 1)
    };
    let point = Vec3::new(0.0, 0.0, 1.0);
    let mut previous = 0.0;
    for intensity in [0.1, 0.5, 1.0, 2.0] {
        let value = require_gpu!(shoot(intensity)).luma(point);
        assert!(
            value > previous + 0.01,
            "intensity {intensity} is not brighter: {value}"
        );
        previous = value;
    }
}

#[test]
fn colours_stay_neutral() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 4.0), Vec3::ZERO);
    let grey = Material {
        base_color: Vec4::new(0.0, 0.0, 0.0, 1.0),
        ..glowing(Vec3::ONE, 0.2)
    };
    scene.cube(
        Vec3::ZERO,
        Vec3::splat(2.0),
        Material {
            roughness: 1.0,
            ..grey
        },
    );
    let color =
        require_gpu!(scene.shoot("neutral_grey", &off(), 1)).color(Vec3::new(0.0, 0.0, 1.0));
    let spread = color.max_element() - color.min_element();
    assert!(spread < 0.05, "grey light looks tinted: {color}");
}

#[test]
fn ssr_does_not_shine_through_what_covers_the_mirror() {
    let shoot = |ssr: bool| {
        let mut scene = mirror_scene(Vec3::ONE);
        let cover = Material {
            base_color: Vec4::new(0.0, 0.0, 0.0, 0.98),
            ..matte(0.0, 0.0, 0.0)
        };
        scene.cube(Vec3::Y * 0.05, Vec3::new(20.0, 0.02, 20.0), cover);
        let on = if ssr {
            reflections(QualityTier::Medium)
        } else {
            off()
        };
        Some(
            scene
                .shoot(&format!("ssr_covered_{ssr}"), &on, 1)?
                .color(REFLECTION),
        )
    };
    let without = require_gpu!(shoot(false));
    let with = shoot(true).expect("there is a GPU");
    assert!((with - without).length() < 0.05, "{without} became {with}");
}
