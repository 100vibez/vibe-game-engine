//! Debug views, which replace the picture with renderer internals.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::DebugVisualization;
use vibe_engine::renderer::{LampShadows, QualityTier, RenderConfig, SunShadows};

fn view(scene: &TestScene, mode: DebugVisualization) -> Option<Shot> {
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    config.debug.mode = Some(mode);
    scene.shoot(&format!("debug_{mode:?}"), &config, 2)
}

// REQ-RND-007
#[test]
fn depth_views_are_the_right_way_up() {
    // One cube in the upper half of the picture, and nothing below it.
    let cube = Vec3::new(0.0, 1.5, 0.0);
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 6.0), Vec3::ZERO);
    scene.cube(cube, Vec3::ONE, matte(0.5, 0.5, 0.5));
    for mode in [DebugVisualization::Depth, DebugVisualization::HiZ] {
        let shot = require_gpu!(view(&scene, mode));
        let (x, y) = shot.pixel(cube);
        let at_cube = luma(shot.color_at(x, y));
        let mirrored = luma(shot.color_at(x, HEIGHT - 1 - y));
        assert!(
            at_cube > mirrored + 0.1,
            "{mode:?}: cube {at_cube}, below it {mirrored}"
        );
    }
}

// REQ-RND-029
#[test]
fn the_level_of_the_hiz_view_is_a_setting() {
    // A ball in front of a wall: the finer level shows its round edge, a coarse level
    // shows it in large blocks.
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 6.0), Vec3::ZERO);
    scene.cube(
        Vec3::new(0.0, 0.0, -3.0),
        Vec3::new(20.0, 20.0, 0.2),
        matte(0.5, 0.5, 0.5),
    );
    scene.sphere(Vec3::ZERO, 2.0, matte(0.5, 0.5, 0.5));
    let shoot = |level: u32| {
        let mut config = RenderConfig::default();
        config.debug.mode = Some(DebugVisualization::HiZ);
        config.debug.hiz_mip = level;
        scene.shoot(&format!("debug_hiz_level_{level}"), &config, 2)
    };
    let fine = require_gpu!(shoot(0));
    let coarse = require_gpu!(shoot(4));
    let changed = coarse.changed_pixels(&fine);
    assert!(
        changed > 100,
        "level 4 changes only {changed} pixels of level 0"
    );
}

// REQ-RND-007
#[test]
fn cascade_view_shows_the_nearest_cascade_at_the_bottom() {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_shadows(true));
    let shot = require_gpu!(view(&scene, DebugVisualization::ShadowCascades));
    // The first cascade is red.
    let near = shot.color_at(WIDTH / 2, HEIGHT - 5);
    let far = shot.color(Vec3::new(0.0, 0.0, -20.0));
    assert!(
        near.x > near.y + 0.2 && near.x > near.z + 0.2,
        "near: {near}"
    );
    assert!(
        (near - far).length() > 0.2,
        "near {near} and far {far} match"
    );
}

// REQ-RND-007
#[test]
fn shadow_map_view_shows_the_casters() {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_shadows(true));
    let mut config = RenderConfig::default();
    config.debug.mode = Some(DebugVisualization::ShadowAtlas);
    // Two cascades.
    config.sun_shadows = SunShadows::of(QualityTier::Medium);
    config.lamp_shadows = LampShadows::of(QualityTier::Medium);
    let shot = require_gpu!(scene.shoot("shadow_atlas", &config, 1));
    // The first cascade is the top left quarter, and the fourth is unused.
    let first = shot.color_at(WIDTH / 4, HEIGHT / 4);
    let unused = shot.color_at(WIDTH * 3 / 4, HEIGHT * 3 / 4);
    assert!(first.x > first.y + 0.1, "first cascade is not red: {first}");
    assert!(luma(unused) < 0.05, "unused quarter is not black: {unused}");
}

// REQ-RND-007
#[test]
fn overdraw_view_counts_hidden_surfaces() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 8.0), Vec3::ZERO);
    for z in 0..4 {
        let position = Vec3::new(-1.5, 0.0, -2.0 * z as f32);
        scene.cube(position, Vec3::ONE, matte(0.5, 0.5, 0.5));
    }
    scene.cube(Vec3::new(1.5, 0.0, 0.0), Vec3::ONE, matte(0.5, 0.5, 0.5));
    let shot = require_gpu!(view(&scene, DebugVisualization::Overdraw));
    let one = shot.luma(Vec3::new(1.5, 0.0, 0.5));
    let four = shot.luma(Vec3::new(-1.2, 0.0, 0.5));
    assert!(four > one + 0.1, "one layer {one}, several layers {four}");
}

// REQ-RND-007
#[test]
fn debug_views_are_shown_when_the_render_size_is_smaller() {
    let cube = Vec3::new(0.0, 1.5, 0.0);
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 6.0), Vec3::ZERO);
    scene.cube(cube, Vec3::ONE, matte(0.5, 0.5, 0.5));
    let full = require_gpu!(view(&scene, DebugVisualization::Depth));
    let mut config = RenderConfig::default();
    config.debug.mode = Some(DebugVisualization::Depth);
    config.output.scale = 0.5;
    let half = require_gpu!(scene.shoot("debug_depth_half", &config, 2));
    let difference = full.difference(&half);
    assert!(difference < 0.02, "half size differs by {difference}");
}

mod materials;
