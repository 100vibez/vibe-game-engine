//! A part of a picture shows nothing of what is beside it (REQ-RND-044, criterion 5).

use super::stage::*;
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{PictureRect, Sprite};
use vibe_engine::SpriteAnimation;

const SHEET: [&str; 2] = ["sheet.png", "sheet.png.vmeta"];

/// A picture that is red in `cell`, and green everywhere else.
fn sheet(size: u32, cell: PictureRect) -> Vec<u8> {
    let inside = |at: u32, first: u32, length: u32| (first..first + length).contains(&at);
    picture(size, size, |x, y| {
        if inside(x, cell.x, cell.width) && inside(y, cell.y, cell.height) {
            [255, 0, 0, 255]
        } else {
            [0, 255, 0, 255]
        }
    })
}

/// Cells of a sheet with 64x64 pixels: on multiples of 16, on no multiple of 2, and at the
/// edge.
const CELLS: [PictureRect; 3] = [
    PictureRect::new(16, 32, 16, 16),
    PictureRect::new(17, 33, 15, 13),
    PictureRect::new(48, 0, 16, 16),
];

#[test]
fn req_rnd_044_a_part_of_a_picture_shows_nothing_beside_it() {
    let of_view = |view| CELLS.map(|cell| (view, cell));
    for (view, cell) in VIEWS.into_iter().flat_map(of_view) {
        let bytes = sheet(64, cell);
        let soft = vec![(SHEET[0], bytes.clone())];
        let hard = pixel_art(SHEET, bytes).to_vec();
        for (files, what) in [(soft, "linear"), (hard, "nearest")] {
            let mut stage = require_gpu!(Stage::new(view, &files));
            check_cell(&mut stage, cell, &format!("{view:?}, {cell:?}, {what}"));
        }
    }
}

/// Draws the cell from 7 times as large as it is to one pixel of the screen for 20 of the
/// picture, seen from the front and from the side.
fn check_cell(stage: &mut Stage, cell: PictureRect, what: &str) {
    let turned = Quat::from_rotation_z(0.3) * Quat::from_rotation_y(0.8);
    for pixels in [0.14, 0.9, 1.0, 1.7, 3.3, 8.0, 20.0] {
        let sprite = Sprite::new(SHEET[0])
            .with_rect(cell)
            .with_pixels_per_unit(pixels);
        let larger = Vec3::splat((pixels / 4.0).max(1.0));
        let side = Transform::default()
            .with_rotation(turned)
            .with_scale(larger);
        for place in [at(0.37, 0.21, 0.0), side] {
            let screen = stage.alone(sprite.clone(), place);
            assert!(screen.brightest(0) > 250, "{what}, {pixels}: not seen");
            let beside = screen.brightest(1);
            assert_eq!(beside, 0, "{what}, {pixels}: what is beside it shows");
        }
    }
}

/// A cell that lies on multiples of 16 pixels uses the smaller versions of the sheet: lines of
/// one pixel become an even grey, and do not flicker.
#[test]
fn req_rnd_044_a_cell_on_a_grid_is_read_from_the_smaller_versions() {
    let lines = picture(
        64,
        64,
        |x, _| if x % 2 == 0 { [255; 4] } else { [0, 0, 0, 255] },
    );
    let mut stage = require_gpu!(Stage::new(View::Flat, &[(SHEET[0], lines)]));
    let grey = srgb(0.5);
    let on_grid = PictureRect::new(16, 32, 16, 16);
    let sprite = |rect| {
        Sprite::new(SHEET[0])
            .with_rect(rect)
            .with_pixels_per_unit(4.0)
    };
    // The middle of a pixel of the screen is in the middle of one of the picture.
    let place = at(0.125, 0.0, 0.0);
    let shrunk = stage.alone(sprite(on_grid), place);
    for (x, y) in [(-1.5, 1.5), (-0.5, 0.5), (0.5, -0.5), (1.5, -1.5)] {
        shrunk.shows([x, y], [grey; 3], "on the grid");
    }
    // One that does not lie on it is read from the full size.
    let beside = stage.alone(sprite(PictureRect::new(17, 32, 16, 16)), place);
    assert!(!is_near(beside.at(0.5, 0.5), [grey; 3], 20));
}

// REQ-RND-044, criterion 7
#[test]
fn req_rnd_044_outside_the_picture_its_edge_goes_on() {
    // Red at the left, blue at the right edge.
    let edges = picture(8, 8, |x, _| match x {
        7 => [0, 0, 255, 255],
        _ => [255, 0, 0, 255],
    });
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &[(SHEET[0], edges.clone())]));
        let sprite = |rect| {
            Sprite::new(SHEET[0])
                .with_rect(rect)
                .with_pixels_per_unit(0.25)
        };
        let over = stage.alone(sprite(PictureRect::new(4, 4, 8, 8)), Transform::default());
        assert_eq!(over.extent(), Some([-16.0, 16.0, 16.0, -16.0]), "{view:?}");
        over.shows([-14.0, 0.5], RED, "inside");
        over.shows([14.0, 0.5], BLUE, "outside");
        let far = PictureRect::new(100_000, 100_000, 8, 8);
        let far = stage.alone(sprite(far), Transform::default());
        assert_eq!(far.extent(), Some([-16.0, 16.0, 16.0, -16.0]), "{view:?}");
        far.shows([0.5, 0.5], BLUE, "far outside");
    }
}

/// A system shows another cell each frame (#657 builds on this).
#[test]
fn req_rnd_044_the_part_can_change_every_frame() {
    let cells = picture(48, 16, |x, _| match x / 16 {
        0 => [255, 0, 0, 255],
        1 => [0, 255, 0, 255],
        _ => [0, 0, 255, 255],
    });
    let mut stage = require_gpu!(Stage::new(View::Flat, &[(SHEET[0], cells)]));
    let sprite = Sprite::new(SHEET[0]).with_pixels_per_unit(1.0);
    let entity: Entity = stage.add(sprite, Transform::default());
    for (x, expected) in [(0, RED), (16, GREEN), (32, BLUE), (0, RED)] {
        let world = stage.renderer.world_mut();
        let mut sprite = world.get_mut::<Sprite>(entity).expect("the sprite");
        sprite.rect = Some(PictureRect::new(x, 0, 16, 16));
        stage.shoot().shows([0.5, 0.5], expected, "the cell");
    }
}

/// A world without systems, as the view of the editor is one, shows the first frame of what a
/// sprite plays, and goes no further (REQ-RND-050, criterion 8).
#[test]
fn req_rnd_050_a_scene_that_is_not_played_shows_the_first_frame() {
    let text = "picture = 'sheet.png'\n[grid]\ncell = [16, 16]\ncolumns = 4\nrows = 4\n\
                [lists.turn]\ntime = 0.01\nframes = [5, 6]\n";
    let files = [
        (SHEET[0], sheet(64, PictureRect::new(16, 16, 16, 16))),
        ("hero.vsheet", text.as_bytes().to_vec()),
    ];
    let mut stage = require_gpu!(Stage::new(View::Flat, &files));
    let entity = stage.add(
        Sprite::default().with_pixels_per_unit(1.0),
        Transform::default(),
    );
    let world = stage.renderer.world_mut();
    world.insert(entity, SpriteAnimation::new("hero.vsheet", "turn"));
    for _ in 0..3 {
        let screen = stage.shoot();
        screen.shows([0.5, 0.5], RED, "the first frame");
        assert_eq!(screen.extent(), Some([-8.0, 8.0, 8.0, -8.0]));
    }
}
