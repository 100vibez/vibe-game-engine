//! Layers of tile maps, drawn by the pass of the sprites (REQ-RND-058).

use super::stage::*;
use crate::common::*;
use crate::texture_settings::File;
use vibe_engine::assets::Tile;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{PictureRect, Sprite};
use vibe_engine::TileLayer;

pub const PICTURE: [&str; 2] = ["tiles.png", "tiles.png.vmeta"];
pub const WHITE: [u8; 3] = [255; 3];
const BLACK: [u8; 3] = [0; 3];

/// Four cells of 8 x 8 pixels in a row: red, green, blue, and one in four colours: red at the
/// upper left, green at the upper right, blue at the lower left and white at the lower right.
fn cells() -> Vec<u8> {
    let colour = |pixel: [u8; 3]| [pixel[0], pixel[1], pixel[2], 255];
    picture(32, 8, |x, y| match (x / 8, x % 8 < 4, y < 4) {
        (0, ..) => colour(RED),
        (1, ..) => colour(GREEN),
        (2, ..) => colour(BLUE),
        (_, true, true) => colour(RED),
        (_, false, true) => colour(GREEN),
        (_, true, false) => colour(BLUE),
        (_, false, false) => colour(WHITE),
    })
}

/// The picture, its sheet, and a map with `tiles`.
pub fn files(tiles: &str) -> Vec<File> {
    let sheet = "picture = 'tiles.png'\n[grid]\ncell = [8, 8]\ncolumns = 4\nrows = 1\n";
    let mut files = pixel_art(PICTURE, cells()).to_vec();
    files.push(("tiles.vsheet", sheet.as_bytes().to_vec()));
    let map = format!("tiles = '''\n{tiles}\n'''\n");
    files.push(("map.vtiles", map.into_bytes()));
    files
}

/// A layer of the map, with tiles of `side` units.
pub fn layer(side: f32) -> TileLayer {
    TileLayer::new("map.vtiles", "tiles.vsheet").with_tile_size(side, side)
}

pub fn add_layer(stage: &mut Stage, layer: TileLayer, place: Transform) -> Entity {
    stage.renderer.world_mut().spawn((layer, place))
}

// REQ-RND-058, criterion 1
#[test]
fn req_rnd_058_a_layer_shows_its_tiles_below_and_right_of_its_entity() {
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &files("0 1\n2 .")));
        let entity = add_layer(&mut stage, layer(8.0), at(-8.0, 8.0, 0.0));
        let screen = stage.shoot();
        screen.shows([-4.0, 4.0], RED, &format!("{view:?}, column 0, row 0"));
        screen.shows([4.0, 4.0], GREEN, "column 1, row 0");
        screen.shows([-4.0, -4.0], BLUE, "column 0, row 1");
        screen.shows([4.0, -4.0], BLACK, "no tile");
        assert_eq!(screen.extent(), Some([-8.0, 8.0, 8.0, -8.0]), "{view:?}");
        // The layer follows its entity: twice as large, from the same corner.
        let world = stage.renderer.world_mut();
        world.get_mut::<Transform>(entity).expect("a layer").scale = Vec3::splat(2.0);
        let larger = stage.shoot();
        assert_eq!(larger.extent(), Some([-8.0, 8.0, 24.0, -24.0]), "{view:?}");
        larger.shows([20.0, 4.0], GREEN, "twice as large");
    }
}

// REQ-RND-058, criterion 2
#[test]
fn req_rnd_058_a_tile_is_mirrored_and_turned() {
    let mut stage = require_gpu!(Stage::new(View::Flat, &files("3 3x 3y 3r")));
    add_layer(&mut stage, layer(8.0), at(-16.0, 4.0, 0.0));
    let screen = stage.shoot();
    // Each tile from its upper left quarter to its lower right one.
    let expected = [
        [RED, GREEN, BLUE, WHITE],
        [GREEN, RED, WHITE, BLUE],
        [BLUE, WHITE, RED, GREEN],
        // A quarter turn to the left: the upper right quarter is now at the upper left.
        [GREEN, WHITE, RED, BLUE],
    ];
    for (tile, colours) in (0..).zip(expected) {
        let left = -16.0 + 8.0 * tile as f32;
        let quarters = [[2.0, 2.0], [6.0, 2.0], [2.0, -2.0], [6.0, -2.0]];
        for ([x, y], colour) in quarters.into_iter().zip(colours) {
            screen.shows([left + x, y], colour, &format!("tile {tile}"));
        }
    }
}

// REQ-RND-058, criterion 3
#[test]
fn req_rnd_058_layers_and_sprites_are_drawn_in_the_order_of_their_depth() {
    let mut stage = require_gpu!(Stage::new(View::Flat, &files("0 0\n0 0")));
    // Red below, a green sprite over it, and one blue tile over the sprite.
    add_layer(&mut stage, layer(8.0), at(-8.0, 8.0, 0.0));
    let green = Sprite::new(PICTURE[0])
        .with_rect(PictureRect::new(8, 0, 8, 8))
        .with_pixels_per_unit(1.0);
    stage.add(green, at(0.0, 0.0, 1.0));
    let blue = add_layer(&mut stage, layer(8.0), at(0.0, 0.0, 2.0));
    let world = stage.renderer.world_mut();
    let mut front = world.get_mut::<TileLayer>(blue).expect("a layer");
    front.set_tile(0, 0, Some(Tile::new(2)));
    front.set_tile(1, 0, None);
    front.set_tile(0, 1, None);
    front.set_tile(1, 1, None);
    let screen = stage.shoot();
    screen.shows([-6.0, 6.0], RED, "the layer behind");
    screen.shows([-2.0, 2.0], GREEN, "the sprite");
    screen.shows([2.0, -2.0], BLUE, "the layer in front");
    // At the same depth as the sprite, the layer of the later entity is in front.
    let world = stage.renderer.world_mut();
    world
        .get_mut::<Transform>(blue)
        .expect("a layer")
        .position
        .z = 1.0;
    stage.shoot().shows([2.0, -2.0], BLUE, "at the same depth");
}

// REQ-RND-058, criterion 6
#[test]
fn req_rnd_058_a_picture_that_failed_shows_white_and_a_missing_map_shows_nothing() {
    let mut files = files("0 1");
    files.retain(|(name, _)| !name.starts_with("tiles.png"));
    let mut stage = require_gpu!(Stage::new(View::Flat, &files));
    add_layer(&mut stage, layer(8.0), at(-8.0, 8.0, 0.0));
    let missing = TileLayer::new("nowhere.vtiles", "tiles.vsheet").with_tile_size(8.0, 8.0);
    add_layer(&mut stage, missing, at(-8.0, -20.0, 0.0));
    for _ in 0..2 {
        let screen = stage.shoot();
        screen.shows([4.0, 4.0], WHITE, "a picture that failed");
        assert_eq!(screen.extent(), Some([-8.0, 8.0, 8.0, 0.0]));
    }
}

// REQ-RND-058, criterion 6
#[test]
fn req_rnd_058_a_cell_that_the_sheet_does_not_have_is_left_out() {
    let mut stage = require_gpu!(Stage::new(View::Flat, &files("0 7 2")));
    add_layer(&mut stage, layer(8.0), at(-12.0, 4.0, 0.0));
    let screen = stage.shoot();
    screen.shows([-8.0, 0.0], RED, "cell 0");
    screen.shows([0.0, 0.0], BLACK, "cell 7");
    screen.shows([8.0, 0.0], BLUE, "cell 2");
}
