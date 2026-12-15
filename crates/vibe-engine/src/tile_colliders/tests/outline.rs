//! The colliders are the outline of the solid tiles, in the plane of the layer
//! (REQ-PHYS-029, criterion 1).

use glam::{Quat, Vec2, Vec3};
use vibe_core::Transform;
use vibe_physics_2d::PhysicsWorld;

use super::super::outline::{Grid, Line, Piece};
use super::{app, grid, segments, spawn_layer, steps};

/// The pieces of the outline of a grid, on every line.
fn pieces(text: &str) -> Vec<(Line, Piece)> {
    let tiles = grid(text);
    let solid = Grid {
        columns: tiles.columns(),
        rows: tiles.rows(),
        solid: |column, row| tiles.tile(column, row).is_some(),
    };
    let lines = solid.lines();
    lines
        .flat_map(|line| solid.pieces_on(line).into_iter().map(move |p| (line, p)))
        .collect()
}

fn piece(start: u32, end: u32, solid_before: bool) -> Piece {
    Piece {
        start,
        end,
        solid_before,
    }
}

#[test]
fn req_phys_029_each_straight_stretch_of_the_outline_is_one_piece() {
    let found = pieces(". 0 0 .\n0 0 1 0");
    let expected = [
        (Line::Across(0), piece(1, 3, false)),
        (Line::Across(1), piece(0, 1, false)),
        (Line::Across(1), piece(3, 4, false)),
        (Line::Across(2), piece(0, 4, true)),
        (Line::Down(0), piece(1, 2, false)),
        (Line::Down(1), piece(0, 1, false)),
        (Line::Down(3), piece(0, 1, true)),
        (Line::Down(4), piece(1, 2, true)),
    ];
    assert_eq!(found, expected);
}

#[test]
fn req_phys_029_pieces_with_the_solid_tiles_on_other_sides_are_two() {
    // Two tiles that touch at a corner: the line between the rows has the lower edge of
    // one and the upper edge of the other.
    let found = pieces("0 .\n. 0");
    let between: Vec<Piece> = found
        .iter()
        .filter(|(line, _)| *line == Line::Across(1))
        .map(|(_, piece)| *piece)
        .collect();
    assert_eq!(between, [piece(0, 1, true), piece(1, 2, false)]);
    assert_eq!(found.len(), 8);
}

#[test]
fn req_phys_029_a_grid_without_solid_tiles_has_no_outline() {
    assert!(pieces(". .\n. .").is_empty());
}

#[test]
fn req_phys_029_the_colliders_are_in_the_plane_of_the_layer() {
    let mut app = app();
    // Tiles of 2 × 0.5 in the layer, and the layer turned a quarter to the left and twice as
    // large: a tile is 1 wide along X in the world and 4 high along Y.
    let layer = spawn_layer(&mut app, grid("0 0 0"), Vec2::new(10.0, 5.0));
    let world = app.world_mut();
    let mut place = world.get_mut::<Transform>(layer).expect("a place");
    place.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    place.scale = Vec3::splat(2.0);
    let mut tiles = world.get_mut::<crate::TileLayer>(layer).expect("a layer");
    tiles.tile_size = [2.0, 0.5];
    steps(&mut app, 2);

    // The upper edge in the plane of the layer: three tiles of 2.
    let found = segments(&mut app, layer);
    assert!(
        found.contains(&(Vec2::ZERO, Vec2::new(6.0, 0.0))),
        "{found:?}"
    );
    assert_eq!(found.len(), 4);
    // In the world, the layer runs up from its corner, and its rows go to +X: the tiles fill
    // x from 10 to 11 and y from 5 to 17.
    let physics = app.world().resource::<PhysicsWorld>();
    let hit = |from: Vec2, to: Vec2| {
        let hit = physics.ray_cast(from, (to - from).normalize(), 100.0, true);
        hit.map(|hit| hit.point)
    };
    let from_the_right = hit(Vec2::new(20.0, 16.0), Vec2::new(0.0, 16.0));
    assert!(from_the_right.is_some_and(|point| (point.x - 11.0).abs() < 1e-4));
    let from_above = hit(Vec2::new(10.5, 30.0), Vec2::new(10.5, 0.0));
    assert!(from_above.is_some_and(|point| (point.y - 17.0).abs() < 1e-4));
    assert_eq!(hit(Vec2::new(12.0, 30.0), Vec2::new(12.0, 0.0)), None);
}
