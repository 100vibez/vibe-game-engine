//! Local exposure (REQ-RND-075, ADR-0125).

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{DirectionalLight, LocalExposure, LocalExposureSettings, RenderConfig};

/// The light of the wall around the window: a room lit by lamps, 1.85 stops below middle
/// grey.
const WALL: f32 = 0.05;
/// The two lights of the stripes of the window, half a stop apart, 3.5 and 4 stops above
/// middle grey: a daylit street seen from the room.
const BARS: [f32; 2] = [2.0, 2.83];
/// The stripes, across the middle of the picture: 2.4 m wide, each stripe about 5 pixels,
/// finer than the cells of the grid, as the texture of a wall is.
const BAR_COUNT: usize = 24;
const BAR_WIDTH: f32 = 0.1;

fn config(local: bool) -> RenderConfig {
    let mut config = RenderConfig::default();
    // The light of the scene is only that of its glowing surfaces.
    config.debug.uniform_sky = Some(0.0);
    if local {
        config.local_exposure = LocalExposure::BilateralGrid(LocalExposureSettings::default());
    }
    config
}

/// The middle of bar `i`.
fn bar(i: usize) -> Vec3 {
    let left = -BAR_WIDTH * BAR_COUNT as f32 / 2.0;
    Vec3::new(left + BAR_WIDTH * (i as f32 + 0.5), 0.0, 0.0)
}

/// A dark wall with a window of bars of two lights in it. With `bright`, the window glows
/// as the bars say; without, it has the light of the wall, so that nothing is far brighter
/// than middle grey.
fn room(bright: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    // A sun without light, so that the scene gets no sun by default.
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    scene.cube(
        Vec3::new(0.0, 0.0, -0.5),
        Vec3::new(30.0, 30.0, 0.5),
        glowing(Vec3::ONE, WALL),
    );
    for i in 0..BAR_COUNT {
        let light = if bright { BARS[i % 2] } else { WALL * 4.0 };
        scene.cube(
            bar(i) + Vec3::new(0.0, 0.0, 0.1),
            Vec3::new(BAR_WIDTH, 2.0, 0.2),
            glowing(Vec3::ONE, light),
        );
    }
    scene
}

/// The brightness (0 to 255) of the pixels of the window, away from its edge, in order.
fn window_lumas(shot: &Shot) -> Vec<f32> {
    let (left, top) = shot.pixel(bar(1) + Vec3::new(0.0, 0.8, 0.2));
    let (right, bottom) = shot.pixel(bar(BAR_COUNT - 2) + Vec3::new(0.0, -0.8, 0.2));
    let mut lumas = Vec::new();
    for y in top..bottom {
        for x in left..right {
            let [r, g, b, _] = shot.image.get_pixel(x, y).0;
            lumas.push(luma(Vec3::new(f32::from(r), f32::from(g), f32::from(b))));
        }
    }
    lumas.sort_by(f32::total_cmp);
    lumas
}

/// The spread of the window from its 10th to its 90th percentile, in levels of 255, and the
/// part of its pixels that are white.
fn window(shot: &Shot) -> (f32, f32) {
    let lumas = window_lumas(shot);
    let at = |part: f32| lumas[((lumas.len() - 1) as f32 * part) as usize];
    let white = lumas.iter().filter(|l| **l >= 253.5).count();
    (at(0.9) - at(0.1), white as f32 / lumas.len() as f32)
}

// REQ-RND-075, criteria 1 and 2
#[test]
fn req_rnd_075_a_bright_window_keeps_its_detail() {
    let scene = room(true);
    let without = require_gpu!(scene.shoot("local_exposure_off", &config(false), 2));
    let with = scene
        .shoot("local_exposure_on", &config(true), 2)
        .expect("there is a GPU");
    let (flat, _) = window(&without);
    let (detail, white) = window(&with);
    assert!(
        detail >= 12.0 && detail >= 2.0 * flat,
        "the window spreads over {detail} levels with local exposure, {flat} without"
    );
    assert!(white < 0.01, "{white} of the window is white");
    let bright = with.luma(Vec3::new(0.0, 0.0, 0.2));
    let wall = with.luma(Vec3::new(3.5, 0.0, -0.25));
    assert!(
        bright > wall + 0.4,
        "the window {bright} next to the wall {wall}"
    );
}

// REQ-RND-075, criterion 3
#[test]
fn req_rnd_075_the_wall_away_from_the_window_stays() {
    let scene = room(true);
    let without = require_gpu!(scene.shoot("local_exposure_wall_off", &config(false), 2));
    let with = scene
        .shoot("local_exposure_wall_on", &config(true), 2)
        .expect("there is a GPU");
    for x in [-4.0, 3.5, 4.0] {
        for y in [-2.0, 0.0, 2.0] {
            let place = Vec3::new(x, y, -0.25);
            let (before, after) = (without.luma(place), with.luma(place));
            assert!(
                (before - after).abs() * 255.0 <= 1.0,
                "the wall at {place} was {before} and is {after}"
            );
        }
    }
}

// REQ-RND-075, criterion 4
#[test]
fn req_rnd_075_a_picture_without_such_light_stays_the_same() {
    let scene = room(false);
    let without = require_gpu!(scene.shoot("local_exposure_dim_off", &config(false), 2));
    let with = scene
        .shoot("local_exposure_dim_on", &config(true), 2)
        .expect("there is a GPU");
    assert_eq!(with.image.as_raw(), without.image.as_raw());
}

// REQ-RND-075, criterion 2
#[test]
fn req_rnd_075_a_small_lamp_stays_white() {
    let mut scene = room(false);
    scene.sphere(Vec3::new(-3.0, 1.5, 0.5), 0.2, glowing(Vec3::ONE, 50.0));
    let with = require_gpu!(scene.shoot("local_exposure_lamp", &config(true), 2));
    let lamp = with.color(Vec3::new(-3.0, 1.5, 0.5));
    assert!(lamp.min_element() > 0.9, "the lamp is {lamp}");
}
