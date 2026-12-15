//! The level: three layers of a tile map, and colliders for the tiles of the ground. The
//! clouds are far away: they go by at half the speed of the level ([`CLOUDS`]).
//!
//! The engine has no colliders for tile maps yet, so the game makes them itself: the solid
//! tiles that touch become a few boxes ([`blocks`]), and each box is a collider of
//! `vibe-physics-2d`.

use vibe_engine::prelude::*;
use vibe_physics_2d as physics;

use crate::{player, PIXELS_PER_UNIT, VIEW};

/// The sheet whose cells the tiles show.
pub const SHEET: &str = "sprites/tiles.vsheet";

/// The width and the height of the level, in tiles and in units of the world. The files in
/// `assets/level/` have this many columns and rows. The level begins at 0, 0.
pub const SIZE: Vec2 = Vec2::new(96.0, 20.0);

/// The layers, from the farthest: the file of their tiles and their Z. The character is at
/// 0, in front of all of them.
const LAYERS: [(&str, f32); 3] = [
    ("level/clouds.vtiles", -3.0),
    ("level/ground.vtiles", -2.0),
    ("level/plants.vtiles", -1.0),
];

/// How fast the clouds go by when the camera moves, as a part of how fast the level does.
pub const CLOUDS: f32 = 0.5;

/// The layer whose tiles are solid.
pub struct Ground;
component!(Ground);

/// Marks a layer of [`Ground`] whose colliders are made.
pub struct HasColliders;
component!(HasColliders);

/// Puts the layers into the world, with their upper left corner at the top of the level.
pub(crate) fn spawn_layers(mut commands: Commands) {
    for (map, z) in LAYERS {
        let corner = Transform::from_position(Vec3::new(0.0, SIZE.y, z));
        let layer = commands.spawn((corner, TileLayer::new(map, SHEET)));
        if map.ends_with("ground.vtiles") {
            commands.insert(layer, Ground);
        }
        if map.ends_with("clouds.vtiles") {
            let far = Parallax::new([CLOUDS, CLOUDS]);
            commands.insert(layer, (far, far_corner(corner)));
        }
    }
}

/// The place of a layer that goes by at [`CLOUDS`], so that it is drawn at `corner` while the
/// camera is at the lower left corner of the level, where it starts. It is a whole number of
/// pixels of the pictures, so that the tiles are on the pixels of the view.
fn far_corner(corner: Transform) -> Transform {
    let start = Vec2::new(VIEW.0 as f32, VIEW.1 as f32) / 2.0 / PIXELS_PER_UNIT;
    let pixels = ((1.0 - CLOUDS) * start * PIXELS_PER_UNIT).round();
    let back = pixels / PIXELS_PER_UNIT;
    corner.with_position(corner.position - back.extend(0.0))
}

/// Makes the colliders of the ground once its tiles are loaded, and then lets the character
/// in, so that it does not fall through a ground that is not there yet.
pub(crate) fn make_colliders(
    mut commands: Commands,
    grids: Res<Assets<TileGrid>>,
    layers: Query<
        (Entity, &Transform, &TileLayer, &TileLayerAssets),
        (With<Ground>, Without<HasColliders>),
    >,
) {
    for (entity, place, layer, files) in &layers {
        let Some(grid) = files.map().and_then(|map| grids.get(&map)) else {
            continue;
        };
        let solid = |column, row| layer.tile(grid, column, row).is_some();
        let corner = place.position.truncate();
        for block in blocks(solid, grid.columns(), grid.rows()) {
            let (middle, half) = block.in_world(corner);
            commands.spawn((
                Transform::from_position(middle.extend(0.0)),
                physics::RigidBodyType::Static,
                // The character runs as fast as the keys say: nothing rubs.
                physics::Collider::cuboid(half.x, half.y).with_friction(0.0),
            ));
        }
        commands.insert(entity, HasColliders);
        player::spawn(&mut commands);
    }
}

/// A rectangle of solid tiles, in columns and rows of the layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Block {
    /// The row of its upper edge, counted from the top one.
    pub row: u32,
    /// The column of its left edge.
    pub column: u32,
    /// How many tiles wide it is.
    pub columns: u32,
    /// How many tiles high it is.
    pub rows: u32,
}

impl Block {
    /// Its middle, and half its width and height, in the world, when the upper left corner of
    /// the layer is at `corner` and a tile is one unit.
    #[must_use]
    pub fn in_world(self, corner: Vec2) -> (Vec2, Vec2) {
        let half = Vec2::new(self.columns as f32, self.rows as f32) / 2.0;
        let from_corner = Vec2::new(self.column as f32 + half.x, -(self.row as f32) - half.y);
        (corner + from_corner, half)
    }
}

/// The solid tiles of a grid as few rectangles: the tiles of a row that touch are one block,
/// and a block grows down while the row below has a block of the same columns. A tile is
/// `solid(column, row)`.
///
/// Fewer colliders cost less, and a body that slides over one long box does not catch on the
/// seams between small ones.
#[must_use]
pub fn blocks(solid: impl Fn(u32, u32) -> bool, columns: u32, rows: u32) -> Vec<Block> {
    let mut done = Vec::new();
    // The blocks that reach the row before.
    let mut open: Vec<Block> = Vec::new();
    for row in 0..rows {
        let mut reaching = Vec::new();
        for (column, width) in runs(&solid, row, columns) {
            reaching.push(grow_or_start(&mut open, row, column, width));
        }
        done.append(&mut open);
        open = reaching;
    }
    done.append(&mut open);
    done.sort_unstable();
    done
}

/// The block of the row before with the same columns, one row higher, or else a new block.
fn grow_or_start(open: &mut Vec<Block>, row: u32, column: u32, columns: u32) -> Block {
    let same = open
        .iter()
        .position(|block| block.column == column && block.columns == columns);
    let Some(index) = same else {
        return Block {
            row,
            column,
            columns,
            rows: 1,
        };
    };
    let above = open.swap_remove(index);
    Block {
        rows: above.rows + 1,
        ..above
    }
}

/// The solid tiles of a row that touch, as their first column and their number.
fn runs(solid: &impl Fn(u32, u32) -> bool, row: u32, columns: u32) -> Vec<(u32, u32)> {
    let mut found = Vec::new();
    let mut column = 0;
    while column < columns {
        let first = column;
        while column < columns && solid(column, row) {
            column += 1;
        }
        if column > first {
            found.push((first, column - first));
        }
        column += 1;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(text: &str) -> TileGrid {
        TileGrid::parse(&format!("tiles = '''\n{text}\n'''")).expect("a grid")
    }

    fn blocks_of(grid: &TileGrid) -> Vec<Block> {
        let solid = |column, row| grid.tile(column, row).is_some();
        blocks(solid, grid.columns(), grid.rows())
    }

    fn block(column: u32, row: u32, columns: u32, rows: u32) -> Block {
        Block {
            row,
            column,
            columns,
            rows,
        }
    }

    #[test]
    fn tiles_that_touch_in_a_row_are_one_block() {
        let tiles = grid("0 0 . 4 4 4\n. . . . . 4");
        let found = blocks_of(&tiles);
        assert_eq!(
            found,
            [block(0, 0, 2, 1), block(3, 0, 3, 1), block(5, 1, 1, 1)]
        );
    }

    #[test]
    fn a_block_grows_down_while_the_row_below_has_the_same_columns() {
        let tiles = grid("1 0 1x .\n3 2 3x .\n3 2 3x 4\n. 5 . .");
        let found = blocks_of(&tiles);
        let expected = [block(0, 0, 3, 2), block(0, 2, 4, 1), block(1, 3, 1, 1)];
        assert_eq!(found, expected);
    }

    #[test]
    fn a_block_is_placed_from_the_upper_left_corner_down() {
        let (middle, half) = block(2, 1, 4, 2).in_world(Vec2::new(0.0, 14.0));
        assert_eq!(middle, Vec2::new(4.0, 12.0));
        assert_eq!(half, Vec2::new(2.0, 1.0));
    }

    /// The files of the level, read as the engine reads them.
    fn level_file(name: &str) -> TileGrid {
        let path = format!("{}/level/{name}", crate::ASSETS);
        let text = std::fs::read_to_string(&path).expect("the file of the level");
        TileGrid::parse(&text).expect("tiles that the engine reads")
    }

    #[test]
    fn every_layer_has_the_size_of_the_level() {
        for name in ["clouds.vtiles", "ground.vtiles", "plants.vtiles"] {
            let tiles = level_file(name);
            let size = Vec2::new(tiles.columns() as f32, tiles.rows() as f32);
            assert_eq!(size, SIZE, "{name}");
        }
    }

    fn covers(block: &Block, column: u32, row: u32) -> bool {
        (block.column..block.column + block.columns).contains(&column)
            && (block.row..block.row + block.rows).contains(&row)
    }

    #[test]
    fn the_blocks_of_the_ground_cover_each_solid_tile_once() {
        let ground = level_file("ground.vtiles");
        let found = blocks_of(&ground);
        for row in 0..ground.rows() {
            for column in 0..ground.columns() {
                let covering = found.iter().filter(|block| covers(block, column, row));
                let expected = usize::from(ground.tile(column, row).is_some());
                assert_eq!(covering.count(), expected, "column {column}, row {row}");
            }
        }
        // Some hundred solid tiles, in a few boxes.
        assert!(found.len() < 30, "{}", found.len());
    }
}
