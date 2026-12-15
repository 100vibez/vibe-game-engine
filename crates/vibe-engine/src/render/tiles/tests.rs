//! REQ-RND-065: where tiles are, which blocks change, and their order among the sprites.

use glam::Mat4;
use vibe_assets::{Sheet, Tile, TileGrid};
use vibe_core::ecs::World;

use super::*;

fn entities(count: usize) -> Vec<Entity> {
    let mut world = World::new();
    (0..count).map(|_| world.spawn(())).collect()
}

/// A layer of `tiles` with cells of 16 x 8 pixels, and tiles of 2 x 1 units.
fn layer(tiles: &str, place: Mat4) -> LayerToDraw {
    let text = format!("tiles = '''\n{tiles}\n'''");
    let sheet = "picture = 'a.png'\n[grid]\ncell = [16, 8]\ncolumns = 4\nrows = 1\n";
    LayerToDraw {
        entity: entities(1)[0],
        place,
        shift: Vec3::ZERO,
        grid: Arc::new(TileGrid::parse(&text).expect("tiles")),
        sheet: Arc::new(Sheet::parse(sheet).expect("a sheet")),
        changes: Arc::default(),
        tile_size: [2.0, 1.0],
        color: [1.0; 4],
        picture: 0,
        picture_failed: false,
    }
}

fn axes(layer: &LayerToDraw) -> Axes {
    Axes::of(&layer.place, layer.tile_size).expect("a valid layer")
}

// REQ-RND-065, criterion 1
#[test]
fn req_rnd_065_a_tile_fills_its_place_below_and_right_of_the_entity() {
    let place = Mat4::from_translation(Vec3::new(10.0, 20.0, -3.0));
    let mut layer = layer("0 1\n2 .", place);
    layer.color = [0.5, 2.0, -1.0, 1.5];
    let (rows, missing) = rows_of(&layer, &axes(&layer), [0, 0], 16);
    assert_eq!(
        (rows.len(), missing),
        (3, None),
        "the empty tile has no row"
    );
    let row = rows[2];
    // The third tile is in column 0 and row 1: its middle is one tile wide and one and a half
    // tiles high from the corner.
    assert_eq!(row.place.anchor, [11.0, 18.5, -3.0]);
    assert_eq!(row.anchor, [0.5, 0.5]);
    assert_eq!(row.rect, [32, 0, 16, 8]);
    // 16 pixels are 2 units, and 8 pixels are 1 unit, downwards.
    assert_eq!(row.place.right, [0.125, 0.0, 0.0]);
    assert_eq!(row.place.down, [0.0, -0.125, 0.0]);
    // The colour multiplies that of the picture: no less than 0, and opaque at most.
    assert_eq!(row.color, [0.5, 2.0, 0.0, 1.0]);
}

// REQ-RND-065, criterion 2
#[test]
fn req_rnd_065_a_tile_is_mirrored_and_turned_in_its_place() {
    let layer = layer("0x 0y 0r 0xr", Mat4::IDENTITY);
    let (rows, _) = rows_of(&layer, &axes(&layer), [0, 0], 16);
    let sides = |row: &vibe_renderer::SpriteRow| (row.place.right, row.place.down);
    assert_eq!(sides(&rows[0]), ([-0.125, 0.0, 0.0], [0.0, -0.125, 0.0]));
    assert_eq!(sides(&rows[1]), ([0.125, 0.0, 0.0], [0.0, 0.125, 0.0]));
    // Turned to the left, the 16 pixels of the width go up over the height of 1 unit, and the 8
    // pixels of the height go right over the width of 2 units.
    assert_eq!(sides(&rows[2]), ([0.0, 0.0625, 0.0], [0.25, 0.0, 0.0]));
    assert_eq!(sides(&rows[3]), ([0.0, -0.0625, 0.0], [0.25, 0.0, 0.0]));
    assert!(rows.iter().all(|row| row.place.anchor[1] == -0.5));
}

#[test]
fn req_rnd_065_the_tiles_that_the_game_set_are_made_and_a_cell_outside_the_sheet_is_left_out() {
    let mut layer = layer("0 1\n2 3", Mat4::IDENTITY);
    let mut changes = BTreeMap::new();
    changes.insert([1, 0], None);
    changes.insert([0, 1], Some(Tile::new(9)));
    layer.changes = Arc::new(changes);
    let (rows, missing) = rows_of(&layer, &axes(&layer), [0, 0], 16);
    assert_eq!(missing, Some(9));
    let rects: Vec<[u16; 4]> = rows.iter().map(|row| row.rect).collect();
    assert_eq!(rects, [[0, 0, 16, 8], [48, 0, 16, 8]]);
    // A block has only its own tiles.
    let (rows, _) = rows_of(&layer, &axes(&layer), [1, 1], 1);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].rect, [48, 0, 16, 8]);
}

#[test]
fn req_rnd_065_a_layer_with_numbers_that_mean_nothing_is_not_drawn() {
    let wrong = [
        [0.0, 1.0],
        [1.0, f32::NAN],
        [-1.0, 1.0],
        [f32::INFINITY, 1.0],
    ];
    for size in wrong {
        assert!(Axes::of(&Mat4::IDENTITY, size).is_err(), "{size:?}");
    }
    let nowhere = Mat4::from_translation(Vec3::splat(f32::NAN));
    assert!(Axes::of(&nowhere, [1.0; 2]).is_err());
}

// REQ-RND-065, criterion 4
#[test]
fn req_rnd_065_only_the_places_whose_tile_changed_count() {
    let place = |column, row, tile: Option<u32>| ([column, row], tile.map(Tile::new));
    let before: Changes = Arc::new([place(0, 0, Some(1)), place(5, 5, None)].into());
    let now = [
        place(0, 0, Some(1)),
        place(5, 5, Some(2)),
        place(7, 0, None),
    ];
    let now: Changes = Arc::new(now.into());
    let mut changed = changed_places(&before, &now);
    changed.sort_unstable();
    assert_eq!(changed, [[5, 5], [7, 0]]);
    let fewer: Changes = Arc::new([place(5, 5, None)].into());
    assert_eq!(changed_places(&before, &fewer), [[0, 0]]);
}

// REQ-RND-065, criterion 5
#[test]
fn req_rnd_065_a_block_outside_the_view_is_not_seen() {
    let projection =
        glam::camera::rh::proj::directx::orthographic(-10.0, 10.0, -10.0, 10.0, 0.1, 100.0);
    let view = Mat4::from_translation(Vec3::new(0.0, 0.0, -10.0));
    let frustum = Frustum::from_view_proj(&(projection * view));
    let square = |x: f32, y: f32| {
        let corner = |dx: f32, dy: f32| Vec3::new(x + dx, y + dy, 0.0);
        [
            corner(0.0, 0.0),
            corner(4.0, 0.0),
            corner(0.0, -4.0),
            corner(4.0, -4.0),
        ]
    };
    assert!(is_seen(&frustum, &square(0.0, 0.0)));
    assert!(
        is_seen(&frustum, &square(-12.0, 2.0)),
        "a part is in the view"
    );
    assert!(!is_seen(&frustum, &square(11.0, 0.0)));
    assert!(!is_seen(&frustum, &square(0.0, 15.0)));
}

// REQ-RND-065, criterion 3
#[test]
fn req_rnd_065_a_block_is_drawn_between_the_sprites_by_its_depth() {
    let [a, b, c, layer] = entities(4)[..] else {
        panic!("four entities");
    };
    // Two runs of sprites, from the back to the front.
    let sprites = [(5.0, a), (3.0, b), (1.0, c), (0.0, a)];
    let runs = [0..2, 2..4];
    let sprites_of = |run, rows| Piece::Sprites { run, rows };
    // A block behind all of them, two between the first two, and one in front of all.
    let blocks = [(9.0, layer), (4.0, layer), (4.0, layer), (-1.0, layer)];
    let expected = vec![
        Piece::Block(0),
        sprites_of(0, 0..1),
        Piece::Block(1),
        Piece::Block(2),
        sprites_of(0, 1..2),
        sprites_of(1, 2..4),
        Piece::Block(3),
    ];
    assert_eq!(pieces(&runs, &sprites, &blocks), expected);
    // At the same depth, the order of the entities decides: `layer` comes after `b`.
    let same = [(3.0, layer)];
    let expected = vec![sprites_of(0, 0..2), Piece::Block(0), sprites_of(1, 2..4)];
    assert_eq!(pieces(&runs, &sprites, &same), expected);
    // Without sprites, the blocks keep their order.
    assert_eq!(pieces(&[], &[], &same), [Piece::Block(0)]);
}

/// The rule of the sprites: nothing while the picture is read or its texture is made, white
/// when it failed.
#[test]
fn req_rnd_065_a_layer_waits_for_its_picture_and_is_white_when_it_failed() {
    assert_eq!(Shows::of(false, false), Shows::Nothing);
    assert_eq!(Shows::of(false, true), Shows::White);
    assert_eq!(Shows::of(true, false), Shows::Picture);
    assert_eq!(Shows::of(true, true), Shows::Picture);
}
