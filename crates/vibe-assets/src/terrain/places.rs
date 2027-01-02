//! Whether every post of a terrain has a place of its own in numbers of 32 bits.
//!
//! The picture places a post by its number times the finest spacing, and that from the origin of
//! the terrain. A spacing that is no power of two is rounded in both steps.

use std::collections::BTreeSet;
use std::fmt;

use super::header::TerrainLevel;
use super::TerrainError;

/// What makes two posts of a terrain that lie side by side have one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnePlace {
    /// They lie too far from the origin of the world for the spacing.
    InTheWorld,
    /// Their numbers are too high: they lie too far from post 0 of the terrain for the
    /// spacing, and not too far from the origin of the world.
    ByTheirNumber,
}

impl fmt::Display for OnePlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InTheWorld => {
                "they lie too far from the origin of the world for their spacing; move the \
                 terrain nearer to it, or make the spacing wider"
            }
            Self::ByTheirNumber => {
                "their numbers times the spacing are rounded; number the tiles from nearer to \
                 tile 0, and move the origin of the terrain by as much"
            }
        })
    }
}

/// Along both axes the post after each post of a tile lies further than it.
pub(super) fn told_apart(
    levels: &[TerrainLevel],
    tile_cells: u32,
    origin: [f64; 2],
) -> Result<(), TerrainError> {
    let Some(finest) = levels.first() else {
        return Ok(());
    };
    for (level, axis) in (0..levels.len()).flat_map(|level| [(level, 0), (level, 1)]) {
        let posts = Posts {
            origin: origin[axis] as f32,
            spacing: finest.spacing as f32,
            step: 4_i64.saturating_pow(level as u32),
            cells: i64::from(tile_cells),
        };
        let mut seen = BTreeSet::new();
        let mut tiles = levels[level].tiles.iter();
        let lost = tiles.find_map(|tile| {
            let is_new = seen.insert(tile[axis]);
            let cause = is_new.then(|| posts.in_one_place(tile[axis])).flatten()?;
            Some((*tile, cause))
        });
        if let Some((tile, cause)) = lost {
            let axis = ["x", "z"][axis];
            return Err(TerrainError::OnePlace {
                level,
                tile,
                axis,
                cause,
            });
        }
    }
    Ok(())
}

/// The posts of a level along one axis, placed as the picture places them.
struct Posts {
    origin: f32,
    /// Of the finest level.
    spacing: f32,
    /// From one post of the level to the next, in posts of the finest level.
    step: i64,
    /// Along a side of a tile.
    cells: i64,
}

impl Posts {
    /// Whether two posts of a tile that lie side by side have one place, and why. A GPU may
    /// round the product and the sum one after the other or both at once. Rounded at once, only
    /// how far from the origin of the world they lie can bring them together.
    fn in_one_place(&self, tile: i32) -> Option<OnePlace> {
        let first = i64::from(tile) * self.cells;
        let post = |at: i64| ((first + at) * self.step) as f32;
        let at_once = |at: i64| post(at).mul_add(self.spacing, self.origin);
        let in_turn = |at: i64| self.origin + post(at) * self.spacing;
        if (0..self.cells).any(|at| at_once(at) >= at_once(at + 1)) {
            return Some(OnePlace::InTheWorld);
        }
        let by_number = (0..self.cells).any(|at| in_turn(at) >= in_turn(at + 1));
        by_number.then_some(OnePlace::ByTheirNumber)
    }
}
