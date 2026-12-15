//! The tiles that a game sets (REQ-RND-058, criterion 4).

use std::sync::Arc;

use vibe_assets::{Tile, TileGrid};

use super::TileLayer;

fn grid() -> TileGrid {
    TileGrid::parse("tiles = '''\n0 1\n2 .\n'''").expect("a grid")
}

#[test]
fn req_rnd_058_a_tile_that_the_game_sets_is_read_in_place_of_that_of_the_file() {
    let grid = grid();
    let mut layer = TileLayer::new("a.vtiles", "a.vsheet");
    assert_eq!(layer.tile(&grid, 1, 0), Some(Tile::new(1)));
    layer.set_tile(1, 0, None);
    layer.set_tile(1, 1, Some(Tile::new(5)));
    layer.set_tile(2, 0, Some(Tile::new(5)));
    assert_eq!(layer.tile(&grid, 1, 0), None);
    assert_eq!(layer.tile(&grid, 1, 1), Some(Tile::new(5)));
    assert_eq!(layer.tile(&grid, 0, 1), Some(Tile::new(2)), "not set");
    assert_eq!(layer.tile(&grid, 2, 0), None, "outside the grid");
}

#[test]
fn req_rnd_058_what_the_game_sets_is_not_in_the_data_of_the_component() {
    let mut layer = TileLayer::new("a.vtiles", "a.vsheet");
    layer.set_tile(0, 0, Some(Tile::new(3)));
    let json = serde_json::to_value(&layer).expect("json");
    let expected = serde_json::json!({
        "map": "a.vtiles",
        "sheet": "a.vsheet",
        "tile_size": [1.0, 1.0],
        "color": [1.0, 1.0, 1.0, 1.0],
        "visible": true,
    });
    assert_eq!(json, expected);
    let read: TileLayer = serde_json::from_value(serde_json::json!({"map": "b.vtiles"}))
        .expect("a layer with defaults");
    assert_eq!(read, TileLayer::new("b.vtiles", ""));
}

#[test]
fn req_rnd_058_a_change_shares_nothing_with_a_copy_that_was_read_before() {
    let mut layer = TileLayer::new("a.vtiles", "a.vsheet");
    let before = Arc::clone(layer.changes());
    layer.set_tile(0, 0, Some(Tile::new(3)));
    assert!(before.is_empty());
    assert!(!Arc::ptr_eq(&before, layer.changes()));
    let now = Arc::clone(layer.changes());
    assert!(
        Arc::ptr_eq(&now, layer.changes()),
        "nothing is copied to read it"
    );
}
