//! Sprites with different pictures in one draw call (REQ-RND-067, criteria 2 and 4).

use super::stage::*;
use crate::common::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{RenderConfig, Smoothing, Sprite};

use crate::texture_settings::{nearest, vmeta};

const RED_FILE: &str = "red.png";
const GREEN_FILE: &str = "green.png";
const BLUE_FILE: &str = "blue.png";

/// The draw calls of a frame after some frames, in which the first ones have settled.
fn draw_calls(renderer: &mut HeadlessRenderer) -> u64 {
    renderer.run(3).expect("frames should render");
    renderer.frame_counts().draw_calls
}

fn files() -> Vec<(&'static str, Vec<u8>)> {
    let plain = |[r, g, b]: [u8; 3]| picture(8, 8, move |_, _| [r, g, b, 255]);
    vec![
        (RED_FILE, plain(RED)),
        (GREEN_FILE, plain(GREEN)),
        (BLUE_FILE, plain(BLUE)),
    ]
}

/// Nine half transparent sprites of three pictures, each nearer than the one before and four
/// pixels to the right of it, so that each covers half of the one before. Over black, a pixel
/// where two overlap has half of the nearer one and a quarter of the farther one: drawn in the
/// other order, it would be the other way round.
#[test]
fn req_rnd_067_pictures_that_alternate_in_depth_are_drawn_in_order_in_one_call() {
    for smoothing in [Smoothing::None, Smoothing::Temporal] {
        let config = RenderConfig {
            smoothing,
            ..plain()
        };
        let mut stage = require_gpu!(Stage::with(View::Flat, &files(), &config));
        let without = draw_calls(&mut stage.renderer);
        let pictures = [(RED_FILE, RED), (GREEN_FILE, GREEN), (BLUE_FILE, BLUE)];
        for index in 0..9 {
            let (file, _) = pictures[index % 3];
            let sprite = Sprite::new(file)
                .with_pixels_per_unit(1.0)
                .with_color([1.0, 1.0, 1.0, 0.5]);
            let place = at(index as f32 * 4.0 - 16.0, 0.0, index as f32);
            stage.add(sprite, place);
        }
        stage.renderer.run(8).expect("frames should render");
        assert_eq!(
            draw_calls(&mut stage.renderer),
            without + 1,
            "{smoothing:?}"
        );
        let screen = stage.shoot();
        for index in 1..9 {
            let (_, near) = pictures[index % 3];
            let (_, far) = pictures[(index - 1) % 3];
            let mix = |channel: usize| {
                let part = |color: [u8; 3], share: f32| share * f32::from(color[channel]) / 255.0;
                srgb(part(near, 0.5) + part(far, 0.25))
            };
            let expected = [0, 1, 2].map(mix);
            let x = index as f32 * 4.0 - 18.0;
            let found = screen.at(x, 0.5);
            assert!(
                is_near(found, expected, 2),
                "{smoothing:?}, sprite {index}: {found:?}, not {expected:?}"
            );
        }
    }
}

/// A picture whose colours are mixed and one that is read pixel by pixel, both with smaller
/// versions and drawn smaller, look the same in one draw call as each alone.
#[test]
fn req_rnd_067_a_sprite_looks_the_same_with_other_pictures_in_its_call() {
    let stripes = |x: u32, _| {
        let on = (x / 3).is_multiple_of(2);
        if on {
            [255, 255, 255, 255]
        } else {
            [0, 0, 255, 255]
        }
    };
    let files = vec![
        ("smooth.png", picture(64, 64, stripes)),
        ("hard.png", picture(64, 64, stripes)),
        ("hard.png.vmeta", vmeta(nearest())),
    ];
    let mut stage = require_gpu!(Stage::new(View::Flat, &files));
    let without = draw_calls(&mut stage.renderer);
    let sprite = |file: &str| Sprite::new(file).with_pixels_per_unit(1.7);
    let left = at(-60.0, 0.3, 0.0);
    let right = at(60.0, 0.3, 0.0);
    let smooth = stage.alone(sprite("smooth.png"), left);
    let hard = stage.alone(sprite("hard.png"), right);
    let hard_left = stage.alone(sprite("hard.png"), left);
    assert!(
        smooth != hard_left,
        "the two pictures are read in different ways"
    );

    stage.add(sprite("smooth.png"), left);
    stage.add(sprite("hard.png"), right);
    assert_eq!(draw_calls(&mut stage.renderer), without + 1);
    let together = stage.shoot();
    let pixels = together.0.enumerate_pixels();
    for (x, y, pixel) in pixels {
        let alone = if x < WIDTH / 2 { &smooth } else { &hard };
        assert_eq!(pixel, alone.0.get_pixel(x, y), "at ({x}, {y})");
    }
}
