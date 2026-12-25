//! Bloom without a threshold, mixed into the picture (REQ-RND-076, ADR-0126).

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{Bloom, BloomSettings, DirectionalLight, RenderConfig};

/// The light of the wall: about middle grey, as a sunlit wall in a scene exposed for it.
const WALL: f32 = 0.2;
/// The side of the bright square in the middle of the wall, in metres: 19 pixels.
const SIDE: f32 = 0.4;
/// The width of the glow, in percent of the height: that of five equal levels at the 270 lines
/// of the pictures, for which the criteria were written. The default is narrower.
const WIDTH_OF_FIVE_LEVELS: f32 = 18.0;

fn config(bloom: bool) -> RenderConfig {
    let mut config = RenderConfig::default();
    // The light of the scene is only that of its glowing surfaces.
    config.debug.uniform_sky = Some(0.0);
    if bloom {
        config.bloom = Bloom::Glow(BloomSettings {
            width: WIDTH_OF_FIVE_LEVELS,
            ..BloomSettings::default()
        });
    }
    config
}

/// A wall that fills the picture, with a square of `light` in its middle, or none.
fn wall(light: Option<f32>) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    // A sun without light, so that the scene gets no sun by default.
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    scene.cube(
        Vec3::new(0.0, 0.0, -0.5),
        Vec3::new(30.0, 30.0, 0.5),
        glowing(Vec3::ONE, WALL),
    );
    if let Some(light) = light {
        scene.cube(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(SIDE, SIDE, 0.1),
            glowing(Vec3::ONE, light),
        );
    }
    scene
}

/// How much brighter, in levels of 255, bloom makes the wall next to a square of `light`.
fn glow(name: &str, light: f32) -> Option<f32> {
    let scene = wall(Some(light));
    let without = scene.shoot(&format!("bloom_{name}_off"), &config(false), 1)?;
    let with = scene.shoot(&format!("bloom_{name}_on"), &config(true), 1)?;
    let beside = Vec3::new(SIDE / 2.0 + 0.15, 0.0, 0.0);
    Some((with.luma(beside) - without.luma(beside)) * 255.0)
}

// REQ-RND-076, criterion 1
#[test]
fn req_rnd_076_a_highlight_three_stops_above_its_wall_glows() {
    let gain = require_gpu!(glow("highlight", WALL * 8.0));
    assert!(
        gain >= 4.0,
        "bloom brightens the wall beside it by {gain} levels"
    );
}

// REQ-RND-076, criterion 2
#[test]
fn req_rnd_076_light_below_white_glows_too() {
    let gain = require_gpu!(glow("below_white", WALL * 4.0));
    assert!(
        gain >= 1.5,
        "bloom brightens the wall beside it by {gain} levels"
    );
}

// REQ-RND-076, criterion 3
#[test]
fn req_rnd_076_bloom_adds_no_light() {
    let scene = wall(None);
    let without = require_gpu!(scene.shoot("bloom_even_off", &config(false), 1));
    let with = scene
        .shoot("bloom_even_on", &config(true), 1)
        .expect("there is a GPU");
    let difference = with.difference(&without) * 255.0;
    assert!(
        difference < 0.5,
        "bloom changes an even wall by {difference} levels"
    );
}
