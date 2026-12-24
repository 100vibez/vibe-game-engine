//! A lamp beside a thing near the camera, whose blur hides what is behind it.

use super::stage::*;
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::renderer::Smoothing;

const SIZE: (u32, u32) = (1920, 1080);
const POST: f32 = 0.02;
const FAR: f32 = 20.0;
const NEAR: f32 = 0.6;
/// Half of the width of the post, and where the lamp is, in pixels from the middle.
const HALF: f32 = 60.0;
const LAMP_AT: f32 = 70.0;

/// A dark post before a darker wall, with a lamp of `light` that is seen just beside it.
fn post(light: Option<f32>) -> TestScene {
    let mut scene = dark();
    let wall = Vec3::new(0.0, 0.0, -FAR - 1.0);
    scene.cube(wall, Vec3::new(60.0, 40.0, 0.1), glowing(Vec3::ONE, 0.003));
    let near = pixel_at(NEAR, SIZE.1);
    let size = Vec3::new(2.0 * HALF * near, 1.0, 0.001);
    scene.cube(Vec3::new(0.0, 0.0, -NEAR), size, glowing(Vec3::ONE, POST));
    if let Some(light) = light {
        let far = pixel_at(FAR, SIZE.1);
        let place = Vec3::new(LAMP_AT * far, 0.0, -FAR);
        scene.sphere(place, 6.0 * far, glowing(Vec3::ONE, light));
    }
    scene
}

// REQ-RND-099, criterion 4
#[test]
fn req_rnd_099_a_lamp_beside_a_near_thing_lights_no_more_than_its_own_disc() {
    let mut failed = Vec::new();
    for (focus, aperture) in [
        (1.0, 1.4),
        (1.5, 1.4),
        (1.5, 2.8),
        (1.8, 1.4),
        (3.0, 1.4),
        (3.0, 4.0),
    ] {
        let lens = lens(focus, aperture);
        let seen = |light| {
            let scene = seen_through(post(light), &lens);
            let mut renderer = open(&scene, &config(Smoothing::None), SIZE)?;
            Some(light_of(&mut renderer, 2))
        };
        let bare = require_gpu!(seen(None));
        // Far brighter than what is a disc, and dimmer than that.
        for light in [900.0, 1.5] {
            let with = seen(Some(light)).expect("a GPU");
            let disc = expected(&lens, FAR) * SIZE.1 as f32 / 2.0 + 3.0 + 3.0;
            let middle = [SIZE.0 as f32 / 2.0 + LAMP_AT, SIZE.1 as f32 / 2.0];
            let added = |x: usize, y: usize| with.at(x, y) - bare.at(x, y);
            let (mut most, mut step): (f32, f32) = (0.0, 0.0);
            for y in 440..640 {
                for x in 800..1160 {
                    let away =
                        |x: usize| (x as f32 + 0.5 - middle[0]).hypot(y as f32 + 0.5 - middle[1]);
                    if away(x).min(away(x + 1)) > disc {
                        most = most.max(added(x, y).abs());
                        step = step.max((added(x + 1, y) - added(x, y)).abs());
                    }
                }
            }
            if most > 0.1 * POST || step > 0.05 * POST {
                failed.push(format!(
                    "focus {focus}, f/{aperture}, a lamp of {light}: {most}, step {step}"
                ));
            }
        }
    }
    assert!(failed.is_empty(), "light beyond the disc: {failed:#?}");
}
