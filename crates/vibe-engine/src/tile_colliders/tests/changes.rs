//! A tile that the game makes empty or solid takes its collider away or gives it one, and
//! only the colliders of the lines around it are made again (REQ-PHYS-029, criteria 4 to 6).

use std::collections::HashSet;

use glam::{Vec2, Vec3};
use vibe_assets::{Assets, Tile, TileGrid};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};

use super::{
    app, colliders, grid, place, push, segments, spawn_body, spawn_layer, steps, Line, HALF,
};
use crate::asset_handles::TileLayerAssets;
use crate::tile_colliders::TileColliders;
use crate::tile_layer::TileLayer;

/// A floor of eight tiles whose top is at y = 1, with a gap in column 5.
const FLOOR: &str = ". . . . . . . .\n0 0 0 0 0 . 0 0";

fn set_tile(app: &mut App, layer: Entity, column: u32, row: u32, tile: Option<Tile>) {
    let world = app.world_mut();
    let mut tiles = world.get_mut::<TileLayer>(layer).expect("a layer");
    tiles.set_tile(column, row, tile);
}

#[test]
fn req_phys_029_a_tile_that_the_game_empties_lets_a_body_through() {
    let mut app = app();
    let layer = spawn_layer(&mut app, grid(FLOOR), Vec2::new(0.0, 2.0));
    let body = spawn_body(&mut app, Vec2::new(2.5, 1.0 + HALF.y + 0.5));
    steps(&mut app, 40);
    assert!((place(&app, body).y - HALF.y - 1.0).abs() < 0.01);

    set_tile(&mut app, layer, 2, 1, None);
    steps(&mut app, 40);

    assert!(place(&app, body).y < -1.0, "{}", place(&app, body));
    // The top of the floor is cut in two, and the hole has walls of its own.
    let found = segments(&mut app, layer);
    let top = |a: f32, b: f32| (Vec2::new(a, -1.0), Vec2::new(b, -1.0));
    assert!(found.contains(&top(0.0, 2.0)) && found.contains(&top(3.0, 5.0)));
    assert!(found.contains(&(Vec2::new(2.0, -1.0), Vec2::new(2.0, -2.0))));
}

#[test]
fn req_phys_029_a_tile_that_the_game_fills_holds_a_body_and_joins_the_floor() {
    let mut app = app();
    let layer = spawn_layer(&mut app, grid(FLOOR), Vec2::new(0.0, 2.0));
    steps(&mut app, 1);

    set_tile(&mut app, layer, 5, 1, Some(Tile::new(4)));
    steps(&mut app, 1);
    let dropped = spawn_body(&mut app, Vec2::new(5.5, 1.0 + HALF.y + 0.5));
    let runner = spawn_body(&mut app, Vec2::new(1.0, 1.0 + HALF.y + 0.001));
    steps(&mut app, 30);

    let held = place(&app, dropped);
    assert!((held.y - HALF.y - 1.0).abs() < 0.01, "{held}");
    // The floor is one piece again, so a body that runs over the filled tile at 30 a second
    // does not catch on it.
    let floor = (Vec2::new(0.0, -1.0), Vec2::new(8.0, -1.0));
    assert!(segments(&mut app, layer).contains(&floor));
    let start = place(&app, runner);
    for _ in 0..10 {
        push(&mut app, runner, 30.0);
        steps(&mut app, 1);
    }
    let way = place(&app, runner).x - start.x;
    assert!(way > 0.9 * 30.0 * 10.0 / 60.0, "{way}");
}

/// A grid of 64 × 64 tiles with walls, holes and platforms.
fn large_grid() -> TileGrid {
    let solid = |column: u32, row: u32| {
        let ground = row >= 40 && !(column * 7 + row * 3).is_multiple_of(23);
        let platform = row % 8 == 3 && (column / 5) % 3 == 1;
        let wall = column.is_multiple_of(16) && row > 20;
        ground || platform || wall
    };
    let rows: Vec<String> = (0..64)
        .map(|row| {
            let tiles = (0..64).map(|column| if solid(column, row) { "0" } else { "." });
            tiles.collect::<Vec<_>>().join(" ")
        })
        .collect();
    grid(&rows.join("\n"))
}

/// Whether the collider of a line is that of one of the four lines around the tile in
/// `column`, `row` of a layer at 0, 0 with tiles of 1.
fn around(line: &Line, column: u32, row: u32) -> bool {
    let (a, b) = line.1[0];
    let across = a.y == b.y && [row, row + 1].map(|n| -(n as f32)).contains(&a.y);
    let down = a.x == b.x && [column, column + 1].map(|n| n as f32).contains(&a.x);
    across || down
}

#[test]
fn req_phys_029_only_the_colliders_of_the_lines_around_a_changed_tile_are_made_again() {
    let mut app = app();
    let layer = spawn_layer(&mut app, large_grid(), Vec2::ZERO);
    steps(&mut app, 1);
    assert!(colliders(&mut app, layer).len() > 60);

    for (column, row, tile) in [(30, 50, None), (31, 3, Some(Tile::new(1)))] {
        let before = colliders(&mut app, layer);
        set_tile(&mut app, layer, column, row, tile);
        steps(&mut app, 1);
        let now = colliders(&mut app, layer);

        // A line whose collider is new, gone or of another shape is around the tile.
        let changed: Vec<&Line> = before
            .iter()
            .chain(&now)
            .filter(|line| !(before.contains(line) && now.contains(line)))
            .collect();
        assert!(!changed.is_empty());
        assert!(
            changed.iter().all(|line| around(line, column, row)),
            "{changed:?}"
        );
        // A line that has a collider before and after keeps its entity.
        let kept: HashSet<Entity> = before.iter().map(|line| line.0).collect();
        let made = now.iter().filter(|line| !kept.contains(&line.0)).count();
        assert!(made <= 4 && now.len() <= before.len() + made);

        // The same segments as a layer that is made with the tile in its file.
        let mut fresh = super::app();
        let fresh_layer = spawn_layer_like(&mut fresh, &app, layer);
        steps(&mut fresh, 1);
        assert_eq!(segments(&mut fresh, fresh_layer), segments(&mut app, layer));
    }
}

/// A layer whose file has the tiles that a layer of another app shows, changes included.
fn spawn_layer_like(fresh: &mut App, app: &App, layer: Entity) -> Entity {
    let grid = large_grid();
    let tiles = app.world().get::<TileLayer>(layer).expect("a layer");
    let rows: Vec<String> = (0..grid.rows())
        .map(|row| {
            let words = (0..grid.columns()).map(|column| match tiles.tile(&grid, column, row) {
                Some(tile) => tile.cell.to_string(),
                None => ".".to_owned(),
            });
            words.collect::<Vec<_>>().join(" ")
        })
        .collect();
    spawn_layer(fresh, super::grid(&rows.join("\n")), Vec2::ZERO)
}

#[test]
fn req_phys_029_a_tile_that_stays_solid_makes_nothing_again() {
    let mut app = app();
    let layer = spawn_layer(&mut app, grid(FLOOR), Vec2::new(0.0, 2.0));
    steps(&mut app, 1);
    let before = colliders(&mut app, layer);

    set_tile(&mut app, layer, 1, 1, Some(Tile::new(3)));
    set_tile(&mut app, layer, 2, 0, None);
    steps(&mut app, 1);

    assert_eq!(colliders(&mut app, layer), before);
}

#[test]
fn req_phys_029_the_colliders_follow_the_layer() {
    let mut app = app();
    let layer = spawn_layer(&mut app, grid(FLOOR), Vec2::new(0.0, 2.0));
    let other = spawn_layer(&mut app, grid(FLOOR), Vec2::new(0.0, 2.0));
    steps(&mut app, 1);
    let first = colliders(&mut app, layer);
    assert_eq!(first.len(), 6);

    // Moved: all of them are made again, at the new place.
    let world = app.world_mut();
    let mut moved = world.get_mut::<Transform>(layer).expect("a place");
    moved.position = Vec3::new(0.0, 5.0, -2.0);
    steps(&mut app, 2);
    let again = colliders(&mut app, layer);
    assert_eq!(again.len(), first.len());
    assert!(again.iter().all(|piece| !first.contains(piece)));
    let body = spawn_body(&mut app, Vec2::new(2.5, 5.0));
    steps(&mut app, 40);
    assert!((place(&app, body).y - HALF.y - 4.0).abs() < 0.01);

    // Without the component, or without the layer, there are none.
    app.world_mut().remove::<TileColliders>(layer);
    app.world_mut().despawn(other);
    steps(&mut app, 1);
    assert!(colliders(&mut app, layer).is_empty());
    assert!(colliders(&mut app, other).is_empty());
    let world = app.world_mut();
    let left = world
        .query::<&vibe_physics_2d::Collider>()
        .iter(world)
        .count();
    assert_eq!(left, 1, "the body's collider");
}

/// Puts other tiles under the handle of the tiles that a layer shows.
fn put_grid(app: &mut App, layer: Entity, tiles: TileGrid) {
    let files = app.world().get::<TileLayerAssets>(layer).expect("a layer");
    let map = files.map().expect("a handle");
    let mut grids = app.world_mut().resource_mut::<Assets<TileGrid>>();
    grids.insert_with_id(map.id(), tiles);
}

#[test]
fn req_phys_029_the_colliders_follow_the_tiles_that_a_game_puts_under_the_handle() {
    let mut app = app();
    let layer = spawn_layer(&mut app, grid(FLOOR), Vec2::ZERO);
    set_tile(&mut app, layer, 7, 0, Some(Tile::new(1)));
    steps(&mut app, 1);

    // Without its gap, of another size, and with a tile that the game set in the layer.
    let others = [
        ". . . . . . . .\n0 0 0 0 0 0 0 0",
        "0 0 0",
        ". . . . . . . . .\n0 . 0 . 0 . 0 . 0\n0 0 0 0 0 0 0 0 0",
    ];
    for tiles in others {
        put_grid(&mut app, layer, grid(tiles));
        steps(&mut app, 1);

        let mut fresh = super::app();
        let fresh_layer = spawn_layer(&mut fresh, grid(tiles), Vec2::ZERO);
        set_tile(&mut fresh, fresh_layer, 7, 0, Some(Tile::new(1)));
        steps(&mut fresh, 1);
        assert_eq!(segments(&mut app, layer), segments(&mut fresh, fresh_layer));
    }
}

#[test]
fn req_phys_029_a_grid_with_the_same_outline_makes_nothing_again() {
    let mut app = app();
    let layer = spawn_layer(&mut app, grid(FLOOR), Vec2::ZERO);
    steps(&mut app, 1);
    let before = colliders(&mut app, layer);

    put_grid(&mut app, layer, grid(&FLOOR.replace('0', "3")));
    steps(&mut app, 1);
    assert_eq!(colliders(&mut app, layer), before);

    // A tile that the game empties after that is a change of the new grid.
    set_tile(&mut app, layer, 0, 1, None);
    steps(&mut app, 1);
    assert_ne!(colliders(&mut app, layer), before);
}

#[test]
fn req_phys_029_the_colliders_follow_the_tiles_that_a_game_changes_in_place() {
    let mut app = app();
    let layer = spawn_layer(&mut app, grid(FLOOR), Vec2::ZERO);
    steps(&mut app, 1);
    let other = "0 . . . . . . 0\n0 0 0 0 0 0 0 0";
    let files = app.world().get::<TileLayerAssets>(layer).expect("a layer");
    let map = files.map().expect("a handle");

    let mut grids = app.world_mut().resource_mut::<Assets<TileGrid>>();
    *grids.get_mut(&map).expect("tiles") = grid(other);
    steps(&mut app, 1);

    let mut fresh = super::app();
    let fresh_layer = spawn_layer(&mut fresh, grid(other), Vec2::ZERO);
    steps(&mut fresh, 1);
    assert_eq!(segments(&mut app, layer), segments(&mut fresh, fresh_layer));
}
