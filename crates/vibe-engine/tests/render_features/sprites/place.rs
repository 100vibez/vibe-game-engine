//! Where a sprite is, how large it is, and which colours it has (REQ-RND-044).

use super::stage::*;
use crate::common::*;
use crate::texture_settings::File;
use crate::without_surface::{assert_same_bytes, every_value};
use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{AmbientLight, DirectionalLight, PictureRect, RenderConfig, Sprite};

const ART: [&str; 2] = ["art.png", "art.png.vmeta"];
/// How many units of the world a pixel of the picture covers.
const PIXEL: f32 = 8.0;

/// Another colour for each pixel, with dark and bright values.
fn color(x: u32, y: u32) -> [u8; 3] {
    [
        (20 + x * 70) as u8,
        (5 + y * 120) as u8,
        (250 - x * 60) as u8,
    ]
}

/// A picture of 4x2 pixels.
fn art() -> [File; 2] {
    let pixel = |x, y| {
        let [r, g, b] = color(x, y);
        [r, g, b, 255]
    };
    pixel_art(ART, picture(4, 2, pixel))
}

fn sprite() -> Sprite {
    Sprite::new(ART[0]).with_pixels_per_unit(1.0 / PIXEL)
}

/// Checks that the screen has each pixel of the picture at the place that `place` gives for its
/// middle, which is counted in pixels of the picture from its top left corner.
#[track_caller]
fn shows_art(screen: &Screen, what: &str, place: impl Fn(f32, f32) -> [f32; 2]) {
    for (x, y) in (0..2).flat_map(|y| (0..4).map(move |x| (x, y))) {
        let place = place(x as f32 + 0.5, y as f32 + 0.5);
        screen.shows(place, color(x, y), &format!("{what}, pixel {x} {y}"));
    }
}

// REQ-RND-044, criteria 1 and 2
#[test]
fn req_rnd_044_a_sprite_has_the_size_and_the_colours_of_its_picture() {
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &art()));
        // Light does not change it.
        let world = stage.renderer.world_mut();
        world.insert_resource(AmbientLight::default());
        world.spawn((DirectionalLight::default(), Transform::default()));

        let screen = stage.alone(sprite(), Transform::default());
        let middle = |x: f32, y: f32| [(x - 2.0) * PIXEL, (1.0 - y) * PIXEL];
        shows_art(&screen, "in the middle", middle);
        assert_eq!(screen.extent(), Some([-16.0, 8.0, 16.0, -8.0]), "{view:?}");

        // 100 pixels are one unit of the world, if nothing is said.
        let large = Transform::default().with_scale(Vec3::splat(100.0 * PIXEL));
        let screen = stage.alone(Sprite::new(ART[0]), large);
        shows_art(&screen, "by default", middle);
    }
}

// REQ-RND-044, criterion 1, and REQ-RND-043, criterion 3
#[test]
fn req_rnd_044_in_the_frame_of_a_2d_game_a_sprite_has_the_bytes_of_its_file() {
    let stored = every_value(WIDTH, HEIGHT);
    let file = picture(WIDTH, HEIGHT, |x, y| stored.get_pixel(x, y).0);
    let files = pixel_art(ART, file);
    let stage = Stage::with(View::Flat, &files, &RenderConfig::for_2d());
    let mut stage = require_gpu!(stage);
    let whole = Sprite::new(ART[0]).with_pixels_per_unit(1.0);
    let screen = stage.alone(whole, Transform::default());
    assert_same_bytes(&screen.0, &stored, "a sprite as large as the screen");
}

// REQ-RND-044, criterion 2
#[test]
fn req_rnd_044_the_anchor_is_at_the_entity_and_the_sprite_follows_it() {
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &art()));
        let standing = sprite().with_anchor([0.5, 1.0]);
        let screen = stage.alone(standing.clone(), at(40.0, 24.0, 0.0));
        assert_eq!(screen.extent(), Some([24.0, 40.0, 56.0, 24.0]), "{view:?}");

        // Turned to the left by a quarter, and twice as large: what was right is up.
        let turned = at(40.0, 24.0, 0.0)
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::new(2.0, 1.0, 1.0));
        let screen = stage.alone(standing.clone(), turned);
        shows_art(&screen, "turned", |x, y| {
            [40.0 - (2.0 - y) * PIXEL, 24.0 + (x - 2.0) * 2.0 * PIXEL]
        });

        let corner = sprite().with_anchor([0.0, 0.0]);
        let mirrored = |mirror_x, mirror_y| Sprite {
            mirror_x,
            mirror_y,
            ..corner.clone()
        };
        let screen = stage.alone(mirrored(true, false), Transform::default());
        shows_art(&screen, "left to right", |x, y| [-x * PIXEL, -y * PIXEL]);
        let screen = stage.alone(mirrored(false, true), Transform::default());
        shows_art(&screen, "top to bottom", |x, y| [x * PIXEL, y * PIXEL]);
    }
}

// REQ-RND-044, criterion 3
#[test]
fn req_rnd_044_a_sprite_is_seen_from_both_sides_and_only_when_it_is_visible() {
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &art()));
        let behind =
            Transform::default().with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
        let screen = stage.alone(sprite(), behind);
        shows_art(&screen, "from behind", |x, y| {
            [(2.0 - x) * PIXEL, (1.0 - y) * PIXEL]
        });

        let hidden = Sprite {
            visible: false,
            ..sprite()
        };
        assert_eq!(stage.alone(hidden, Transform::default()).extent(), None);
    }
}

// REQ-RND-044, criterion 7
#[test]
fn req_rnd_044_a_sprite_with_a_wrong_number_is_not_drawn_and_the_others_are() {
    let mut stage = require_gpu!(Stage::new(View::Flat, &art()));
    let empty = PictureRect::new(1, 1, 0, 1);
    let wrong = [
        sprite().with_pixels_per_unit(0.0),
        sprite().with_pixels_per_unit(f32::NAN),
        sprite().with_rect(empty),
        sprite().with_color([f32::NAN, 1.0, 1.0, 1.0]),
    ];
    for sprite in wrong {
        stage.add(sprite, Transform::default());
    }
    assert_eq!(stage.shoot().extent(), None);
    stage.add(sprite(), Transform::default());
    assert_eq!(stage.shoot().extent(), Some([-16.0, 8.0, 16.0, -8.0]));
}

// REQ-RND-044, criterion 4
#[test]
fn req_rnd_044_the_transparency_of_the_picture_and_of_the_colour_are_multiplied() {
    let pixel = |x: u32, _| match x {
        0 => [200, 100, 50, 128],
        _ => [200, 100, 50, 255],
    };
    let files = pixel_art(ART, picture(2, 1, pixel));
    let wall = [90, 180, 30];
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &files));
        // The wall is also a sprite, of one white pixel without a picture.
        let ground = wall.map(light);
        let color = [ground[0], ground[1], ground[2], 1.0];
        let wall = Sprite::default()
            .with_color(color)
            .with_pixels_per_unit(0.01);
        stage.add(wall, at(0.0, 0.0, -1.0));

        let tint = [0.5, 1.0, 2.0, 0.5];
        let screen = stage.alone(sprite().with_color(tint), Transform::default());
        let expected = |alpha: f32| {
            let alpha = alpha * tint[3];
            [0, 1, 2].map(|i| {
                let own = light([200, 100, 50][i]) * tint[i];
                srgb(own * alpha + ground[i] * (1.0 - alpha))
            })
        };
        screen.shows([-4.0, 0.5], expected(128.0 / 255.0), "half transparent");
        screen.shows([4.0, 0.5], expected(1.0), "solid");
        screen.shows([30.0, 0.5], ground.map(srgb), "beside it");
    }
}

// REQ-RND-044, criterion 4
#[test]
fn req_rnd_044_what_is_below_transparent_pixels_does_not_show_at_an_edge() {
    // White in the middle of pixels that are transparent, with a colour that is never seen.
    // Over white, black would show, and over black, green.
    for (below, ground) in [([0, 0, 0, 0], 1.0), ([0, 255, 0, 0], 0.0)] {
        let in_the_middle = |at: u32| (3..13).contains(&at);
        let pixel = |x, y| {
            if in_the_middle(x) && in_the_middle(y) {
                [255; 4]
            } else {
                below
            }
        };
        let files = [("soft.png", picture(16, 16, pixel))];
        for (view, unit) in VIEWS
            .into_iter()
            .flat_map(|view| [(view, 0.11), (view, 3.0)])
        {
            let mut stage = require_gpu!(Stage::new(view, &files));
            let wall = Sprite::default()
                .with_pixels_per_unit(0.002)
                .with_color([ground, ground, ground, 1.0]);
            stage.add(wall, at(0.0, 0.0, -1.0));
            let sprite = Sprite::new("soft.png").with_pixels_per_unit(unit);
            let screen = stage.alone(sprite, at(0.3, 0.2, 0.0));
            let name = format!("{view:?}, {unit} pixels for each unit, over {ground}");
            assert!(screen.brightest(0) > 250, "{name}: not seen");
            for [r, g, b, _] in screen.0.pixels().map(|pixel| pixel.0) {
                let is_grey = r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1;
                assert!(is_grey, "{name}: {:?}", [r, g, b]);
                assert!(ground == 0.0 || r >= 254, "{name}: {r} is dark");
            }
        }
    }
}
