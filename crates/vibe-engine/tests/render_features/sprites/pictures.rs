//! The pictures of sprites: one that is not there, and one with two names (REQ-RND-044).

use super::stage::*;
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::renderer::{PictureRect, Sprite};

// REQ-RND-044, criterion 6
#[test]
fn req_rnd_044_without_its_picture_a_sprite_shows_its_colour() {
    let files = [("broken.png", b"not a picture".to_vec())];
    let mut stage = require_gpu!(Stage::new(View::Flat, &files));
    let blue = [0.0, 0.0, 1.0, 1.0];
    let names = [None, Some("missing.png"), Some("broken.png")];
    for name in names {
        let sprite = Sprite {
            picture: name.map(str::to_owned),
            ..Sprite::default().with_color(blue)
        };
        // One pixel of 24 units.
        let one = sprite.clone().with_pixels_per_unit(1.0 / 24.0);
        // The part that it would show, 20x10 pixels.
        let part = sprite
            .with_rect(PictureRect::new(40, 40, 20, 10))
            .with_pixels_per_unit(0.5);
        for _ in 0..2 {
            let screen = stage.alone(one.clone(), Transform::default());
            assert_eq!(
                screen.extent(),
                Some([-12.0, 12.0, 12.0, -12.0]),
                "{name:?}"
            );
            screen.shows([0.5, 0.5], BLUE, "one pixel");
            let screen = stage.alone(part.clone(), Transform::default());
            assert_eq!(
                screen.extent(),
                Some([-20.0, 10.0, 20.0, -10.0]),
                "{name:?}"
            );
            screen.shows([0.5, 0.5], BLUE, "the part");
        }
    }
}

/// Two spellings of one path are one picture, and one draw call.
#[test]
fn req_rnd_044_a_picture_can_be_named_in_two_ways() {
    let files = [("art/blue.png", picture(8, 8, |_, _| [0, 0, 255, 255]))];
    let mut stage = require_gpu!(Stage::new(View::Flat, &files));
    let sprite = |name| Sprite::new(name).with_pixels_per_unit(1.0);
    stage.add(sprite("art/blue.png"), at(-20.0, 0.0, 0.0));
    // The first frame also draws the maps of the sky.
    stage.shoot();
    let screen = stage.shoot();
    screen.shows([-20.0, 0.5], BLUE, "the first");
    let calls = stage.renderer.frame_counts().draw_calls;
    stage.add(sprite("./art//blue.png"), at(20.0, 0.0, 0.0));
    let screen = stage.shoot();
    screen.shows([-20.0, 0.5], BLUE, "the first");
    screen.shows([20.0, 0.5], BLUE, "the second");
    assert_eq!(stage.renderer.frame_counts().draw_calls, calls);
}
