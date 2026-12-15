//! Tile maps: one entity for each layer, with its tiles in a file of its own (REQ-RND-058,
//! `docs/decisions/ADR-0081-tile-maps.md`).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use vibe_assets::{Tile, TileGrid};

/// One layer of a tile map, at the place of its entity: the tiles of a `.vtiles` file, each a
/// cell of a `.vsheet` file.
///
/// The tiles lie in the plane of X and Y of the entity, as a [`Sprite`](vibe_renderer::Sprite)
/// does, and follow its position, rotation and scale. The entity is at the upper left corner
/// of the first tile: columns go to +X, and rows go down, to -Y, as the lines of the file do.
/// Each tile is [`tile_size`](Self::tile_size) large, and its cell is stretched to fill it.
///
/// A layer is drawn by the pass of the sprites, as one of them: by the depth of its entity
/// along the view, so the Z of each layer puts the layers in their order. Nothing is drawn
/// until the tiles, the sheet and the picture of the sheet are there. A picture that failed
/// shows white, so that the fault is seen.
///
/// ```
/// use vibe_engine::prelude::*;
///
/// fn spawn_ground(mut commands: Commands) {
///     commands.spawn((
///         Transform::from_xyz(0.0, 24.0, -2.0),
///         TileLayer::new("levels/meadow.vtiles", "sprites/meadow.vsheet"),
///     ));
/// }
///
/// fn dig(mut layers: Query<&mut TileLayer>) {
///     for mut layer in &mut layers {
///         layer.set_tile(3, 5, Some(Tile::new(7)));
///     }
/// }
/// ```
///
/// In a scene file, a field that is left out has its default:
///
/// ```json
/// "TileLayer": { "map": "levels/meadow.vtiles", "sheet": "sprites/meadow.vsheet" }
/// ```
///
/// Tiles that a game sets are not written into a scene file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TileLayer {
    /// The tiles, as the path of a `.vtiles` file against the asset root.
    pub map: String,
    /// The sheet whose cells the tiles show, as the path of its file against the asset root.
    pub sheet: String,
    /// The width and the height of a tile, in units of the world, before the scale of the
    /// entity. The layer is not drawn when one of them is not a finite number above 0.
    /// Default: 1 by 1.
    pub tile_size: [f32; 2],
    /// Multiplies the colours and the transparency of the tiles, linear RGBA.
    pub color: [f32; 4],
    /// Whether the layer is drawn.
    pub visible: bool,
    /// The tiles that the game set, by column and row.
    #[serde(skip)]
    changes: Arc<BTreeMap<[u32; 2], Option<Tile>>>,
}
vibe_core::component!(TileLayer);

impl Default for TileLayer {
    fn default() -> Self {
        Self {
            map: String::new(),
            sheet: String::new(),
            tile_size: [1.0; 2],
            color: [1.0; 4],
            visible: true,
            changes: Arc::default(),
        }
    }
}

impl TileLayer {
    /// The tiles of a `.vtiles` file, which show the cells of a `.vsheet` file.
    #[must_use]
    pub fn new(map: impl Into<String>, sheet: impl Into<String>) -> Self {
        Self {
            map: map.into(),
            sheet: sheet.into(),
            ..Self::default()
        }
    }

    /// Sets the size of a tile in the world.
    #[must_use]
    pub fn with_tile_size(mut self, width: f32, height: f32) -> Self {
        self.tile_size = [width, height];
        self
    }

    /// Puts another tile at a column and a row, counted from the upper left one from 0, or
    /// none. The file does not change.
    ///
    /// The renderer makes the rows of the one block of tiles with it again, and nothing else
    /// (REQ-RND-058). A place outside the grid of the file shows nothing.
    pub fn set_tile(&mut self, column: u32, row: u32, tile: Option<Tile>) {
        let changes = Arc::make_mut(&mut self.changes);
        changes.insert([column, row], tile);
    }

    /// The tile at a column and a row: the one that the game set, or else that of `grid`,
    /// the tiles of the file. `None` outside the grid.
    #[must_use]
    pub fn tile(&self, grid: &TileGrid, column: u32, row: u32) -> Option<Tile> {
        if column >= grid.columns() || row >= grid.rows() {
            return None;
        }
        match self.changes.get(&[column, row]) {
            Some(tile) => *tile,
            None => grid.tile(column, row),
        }
    }

    /// The tiles that the game set, shared and not copied.
    pub(crate) fn changes(&self) -> &Arc<BTreeMap<[u32; 2], Option<Tile>>> {
        &self.changes
    }
}

#[cfg(test)]
mod tests;
