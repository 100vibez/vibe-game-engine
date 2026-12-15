//! The rows of the sprite pass for the tiles of a block.

use glam::{Mat4, Vec3};
use vibe_assets::Tile;
use vibe_renderer::{SpritePlace, SpriteRow};

use super::super::extraction::LayerToDraw;

/// Where the tiles of a layer are: the axes and the corner of the layer in the world, and the
/// size of a tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Axes {
    right: Vec3,
    up: Vec3,
    corner: Vec3,
    size: [f32; 2],
}

impl Axes {
    /// The reason why a layer cannot be drawn, for one that cannot.
    pub fn of(place: &Mat4, size: [f32; 2]) -> Result<Self, &'static str> {
        if !size.iter().all(|side| side.is_finite() && *side > 0.0) {
            return Err("`tile_size` has to be two finite numbers above 0");
        }
        let axes = Self {
            right: place.x_axis.truncate(),
            up: place.y_axis.truncate(),
            corner: place.w_axis.truncate(),
            size,
        };
        let numbers = [axes.right, axes.up, axes.corner];
        if !numbers.iter().all(|axis| axis.is_finite()) {
            return Err("the place, the turn and the scale of its entity have to be finite");
        }
        Ok(axes)
    }

    /// The point of the layer at a place counted in tiles: X to the right, Y down.
    pub fn point(&self, x: f32, y: f32) -> Vec3 {
        let [width, height] = self.size;
        self.corner + self.right * (x * width) - self.up * (y * height)
    }

    /// The row of a tile in a column and a row that shows the cell `rect` of the picture.
    pub fn row(
        &self,
        [column, row]: [u32; 2],
        tile: Tile,
        rect: [u32; 4],
        color: [f32; 4],
    ) -> SpriteRow {
        let [width, height] = self.size;
        let [_, _, cell_width, cell_height] = rect.map(|side| side.max(1) as f32);
        let mirrored = |is: bool| if is { -1.0 } else { 1.0 };
        let (x, y) = (mirrored(tile.mirror_x), mirrored(tile.mirror_y));
        // A pixel to the right and one down, in the world. Turned by a quarter to the left,
        // the right of the picture goes up and its down goes right.
        let (right, down) = if tile.turned {
            let right = self.up * (x * height / cell_width);
            (right, self.right * (y * width / cell_height))
        } else {
            let right = self.right * (x * width / cell_width);
            (right, -self.up * (y * height / cell_height))
        };
        let middle = self.point(column as f32 + 0.5, row as f32 + 0.5);
        let [red, green, blue, alpha] = color;
        let color = [
            red.max(0.0),
            green.max(0.0),
            blue.max(0.0),
            alpha.clamp(0.0, 1.0),
        ];
        SpriteRow {
            place: SpritePlace {
                right: right.to_array(),
                down: down.to_array(),
                anchor: middle.to_array(),
            },
            anchor: [0.5; 2],
            rect: rect.map(|number| u16::try_from(number).unwrap_or(u16::MAX)),
            color,
            picture: 0,
            facing: 0,
        }
    }
}

/// The tiles of a layer from `first` (a column and a row) on, `size` in each direction, as rows.
/// Returns the first cell that the sheet does not have, if there is one: its tile is left out.
pub(super) fn rows_of(
    layer: &LayerToDraw,
    axes: &Axes,
    first: [u32; 2],
    size: u32,
) -> (Vec<SpriteRow>, Option<u32>) {
    let grid = &layer.grid;
    let end = |first: u32, all: u32| first.saturating_add(size).min(all);
    let columns = first[0]..end(first[0], grid.columns());
    let rows = first[1]..end(first[1], grid.rows());
    let mut made = Vec::with_capacity(columns.len() * rows.len());
    let mut missing = None;
    for row in rows {
        for column in columns.clone() {
            let tile = match layer.changes.get(&[column, row]) {
                Some(tile) => *tile,
                None => grid.tile(column, row),
            };
            let Some(tile) = tile else {
                continue;
            };
            let Some(rect) = layer.sheet.cell(tile.cell) else {
                missing = missing.or(Some(tile.cell));
                continue;
            };
            made.push(axes.row([column, row], tile, rect, layer.color));
        }
    }
    (made, missing)
}
