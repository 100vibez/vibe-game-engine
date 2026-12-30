//! The colliders of a terrain (REQ-PHYS-046).

use std::collections::BTreeMap;

use glam::Vec3;
use vibe_core::Transform;
use vibe_physics::{Collider, HeightGrid};
use vibe_renderer::terrain::{TerrainData, TileMaps, STEP};

/// The most posts of the rectangle around the tiles of a level that a collider is made of:
/// 2 to the power of 26, a square of 8,192 posts a side. The grid of a level is that whole
/// rectangle, and each of its posts is kept as a number of 32 bits here and again by
/// physics: with more, tiles that lie far apart would ask for more memory than there is.
const MOST_POSTS: i64 = 1 << 26;

/// The cells along x and z of the rectangle around the tiles from `low` to `high`, each of
/// `cells` cells a side. `None` when its posts cannot be counted or are more than
/// [`MOST_POSTS`].
fn cells_around(low: [i32; 2], high: [i32; 2], cells: i64) -> Option<[usize; 2]> {
    let along = |axis: usize| {
        let tiles = i64::from(high[axis]) - i64::from(low[axis]) + 1;
        tiles.checked_mul(cells)
    };
    let count = [along(0)?, along(1)?];
    let posts = count[0]
        .checked_add(1)?
        .checked_mul(count[1].checked_add(1)?)?;
    (posts <= MOST_POSTS).then(|| count.map(|cells| cells as usize))
}

/// The grid of one level as a collider takes it: the rectangle around the tiles of the
/// level, with a hole in each cell that the level does not have or that a finer level has.
pub(super) struct LevelGrid {
    /// Posts along x and z.
    pub posts: [u32; 2],
    /// The distance between two posts, in metres.
    pub spacing: f32,
    /// The middle of the grid: x and z in the world.
    pub middle: [f32; 2],
    /// The heights by rows, in metres.
    pub heights: Vec<f32>,
    /// For each cell by rows whether it is a hole.
    pub holes: Vec<bool>,
}

/// The grid of a level of a terrain. `None` for a level without tiles, and, with the
/// reason in the log, for one that no grid can be made of: its tiles lie so far apart
/// that the rectangle around them has more posts than [`MOST_POSTS`], or the level is
/// wider than whole numbers can say.
pub(super) fn level_grid(data: &TerrainData, level: usize) -> Option<LevelGrid> {
    let tiles = data.levels.get(level)?;
    let cells = i64::from(data.tile_cells);
    let low = [0, 1].map(|axis| tiles.keys().map(|at| at[axis]).min());
    let high = [0, 1].map(|axis| tiles.keys().map(|at| at[axis]).max());
    let (low, high) = ([low[0]?, low[1]?], [high[0]?, high[1]?]);
    // How many times the finest spacing this level has.
    let times = u32::try_from(level).ok();
    let times = times.and_then(|level| STEP.checked_pow(level));
    let Some((count, times)) = cells_around(low, high, cells).zip(times) else {
        log::error!(
            "Level {level} of the terrain has no collider: the rectangle around its tiles, \
             from {low:?} to {high:?}, has more than {MOST_POSTS} posts."
        );
        return None;
    };
    let spacing = data.spacing * times as f32;
    let middle = [0, 1].map(|axis| {
        let first = (i64::from(low[axis]) * cells) as f32 * spacing;
        data.origin[axis] + first + count[axis] as f32 * spacing / 2.0
    });
    let mut grid = LevelGrid {
        posts: [count[0] as u32 + 1, count[1] as u32 + 1],
        spacing,
        middle,
        heights: vec![data.height_low; (count[0] + 1) * (count[1] + 1)],
        holes: vec![true; count[0] * count[1]],
    };
    let finer = level
        .checked_sub(1)
        .and_then(|finer| data.levels.get(finer));
    for (at, maps) in tiles {
        let first = [0, 1].map(|axis| (i64::from(at[axis]) - i64::from(low[axis])) * cells);
        grid.lay(data, first.map(|cells| cells as usize), &maps.heights);
        grid.cut(data, (*at, first.map(|cells| cells as usize)), finer);
    }
    Some(grid)
}

impl LevelGrid {
    /// Puts the heights of a tile, as codes by rows, into the grid: the tile begins at the
    /// post `first` of the grid.
    fn lay(&mut self, data: &TerrainData, first: [usize; 2], codes: &[u16]) {
        let side = data.tile_cells as usize + 1;
        for (index, code) in codes.iter().enumerate() {
            let (x, z) = (index % side, index / side);
            let post = (first[1] + z) * self.posts[0] as usize + first[0] + x;
            self.heights[post] = data.height_low + f32::from(*code) * data.height_step;
        }
    }

    /// Gives the cells of the tile `at`, which begins at the cell `first` of the grid,
    /// their ground: a cell is a hole only where a tile of the finer level lies over it.
    fn cut(
        &mut self,
        data: &TerrainData,
        (at, first): ([i32; 2], [usize; 2]),
        finer: Option<&BTreeMap<[i32; 2], TileMaps>>,
    ) {
        let side = data.tile_cells as usize;
        // A tile of the finer level covers this many cells of this level along a side.
        let covered = (i64::from(data.tile_cells) / i64::from(STEP)).max(1);
        let across = self.posts[0] as usize - 1;
        for cell in 0..side * side {
            let inside = [cell % side, cell / side];
            // The tile of the finer level over this cell, if whole numbers can say it.
            let over = [0, 1].map(|axis| {
                let cell = i64::from(at[axis]) * i64::from(data.tile_cells) + inside[axis] as i64;
                i32::try_from(cell.div_euclid(covered)).ok()
            });
            let is_finer = finer.is_some_and(|finer| match over {
                [Some(x), Some(z)] => finer.contains_key(&[x, z]),
                _ => false,
            });
            self.holes[(first[1] + inside[1]) * across + first[0] + inside[0]] = is_finer;
        }
    }
}

impl LevelGrid {
    /// The grid with every `step`th post alone: 2 or 4, where a tile has a whole number of
    /// such cells; the grid as it is for any other step. A cell is a hole where one of the
    /// cells that it is made of was.
    fn with_step(self, step: u32, tile_cells: u32) -> Self {
        let by = step as usize;
        if !matches!(step, 2 | 4) || !tile_cells.is_multiple_of(step) {
            return self;
        }
        let across = [0, 1].map(|axis| (self.posts[axis] as usize - 1) / by);
        let wide = self.posts[0] as usize;
        let kept = (0..(across[0] + 1) * (across[1] + 1))
            .map(|n| (n % (across[0] + 1) * by, n / (across[0] + 1) * by));
        let hole = |n: usize| {
            let (x, z) = (n % across[0] * by, n / across[0] * by);
            (0..by * by).any(|part| self.holes[(z + part / by) * (wide - 1) + x + part % by])
        };
        Self {
            posts: [across[0] as u32 + 1, across[1] as u32 + 1],
            spacing: self.spacing * step as f32,
            middle: self.middle,
            heights: kept.map(|(x, z)| self.heights[z * wide + x]).collect(),
            holes: (0..across[0] * across[1]).map(hole).collect(),
        }
    }
}

/// The colliders of a terrain, one for each level, each with its place. The finest level
/// has every `step`th of its posts ([`Terrain::collider_step`]).
///
/// [`Terrain::collider_step`]: super::Terrain::collider_step
pub(super) fn colliders(data: &TerrainData, step: u32) -> Vec<(Transform, Collider)> {
    let mut colliders = Vec::new();
    for level in 0..data.levels.len() {
        let Some(grid) = level_grid(data, level) else {
            continue;
        };
        let grid = if level == 0 {
            grid.with_step(step, data.tile_cells)
        } else {
            grid
        };
        if grid.holes.iter().all(|hole| *hole) {
            continue;
        }
        let collider = Collider::heights(&HeightGrid {
            posts: grid.posts,
            spacing: grid.spacing,
            heights: &grid.heights,
            holes: &grid.holes,
        });
        let Some(collider) = collider else {
            log::error!("Level {level} of the terrain cannot be a collider.");
            continue;
        };
        let place = Transform {
            position: Vec3::new(grid.middle[0], 0.0, grid.middle[1]),
            ..Transform::IDENTITY
        };
        colliders.push((place, collider));
    }
    colliders
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use vibe_renderer::terrain::{TerrainData, TileMaps};

    use super::{colliders, level_grid};

    /// One level of level ground with tiles of 16 cells.
    fn terrain(tiles: &[[i32; 2]]) -> TerrainData {
        let maps = TileMaps {
            heights: vec![0; 17 * 17],
            colour: Vec::new(),
            road: None,
        };
        let tiles: BTreeMap<_, _> = tiles.iter().map(|at| (*at, maps.clone())).collect();
        TerrainData {
            origin: [0.0, 0.0],
            spacing: 0.5,
            tile_cells: 16,
            height_low: 0.0,
            height_step: 0.001,
            levels: vec![tiles],
        }
    }

    /// The grid of a level is the rectangle around its tiles. Tiles so far apart that the
    /// posts of that rectangle cannot be counted, or held, make no collider and no panic
    /// (the review of pull request 1730).
    #[test]
    fn tiles_too_far_apart_for_one_grid_make_no_collider() {
        let near = terrain(&[[0, 0], [2, 1]]);
        let grid = level_grid(&near, 0).expect("a grid");
        assert_eq!(grid.posts, [49, 33]);
        assert_eq!(colliders(&near, 1).len(), 1);
        let far = terrain(&[[0, 0], [134_217_727, 0]]);
        assert!(level_grid(&far, 0).is_none());
        assert!(colliders(&far, 1).is_empty());
        let far = terrain(&[[0, i32::MIN], [0, i32::MAX]]);
        assert!(level_grid(&far, 0).is_none());
        // One tile is a small grid wherever it lies: what reads a folder refuses a tile
        // that far out (REQ-ASSET-045), and here it only must not stop the program.
        let far = terrain(&[[134_217_728, 0]]);
        assert_eq!(level_grid(&far, 0).map(|grid| grid.posts), Some([17, 17]));
    }
}
