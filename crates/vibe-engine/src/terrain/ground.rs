//! The colliders of a terrain (REQ-PHYS-046).

use glam::Vec3;
use vibe_core::ecs::{Entity, World};
use vibe_core::Transform;
use vibe_physics::{Collider, HeightGrid};
use vibe_renderer::terrain::{TerrainData, STEP};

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

/// The grid of a level of a terrain, or `None` for a level without tiles.
pub(super) fn level_grid(data: &TerrainData, level: usize) -> Option<LevelGrid> {
    let tiles = data.levels.get(level)?;
    let cells = data.tile_cells as i32;
    let low = [0, 1].map(|axis| tiles.keys().map(|at| at[axis]).min());
    let high = [0, 1].map(|axis| tiles.keys().map(|at| at[axis]).max());
    let (low, high) = ([low[0]?, low[1]?], [high[0]?, high[1]?]);
    let count = [0, 1].map(|axis| ((high[axis] - low[axis] + 1) * cells) as usize);
    let posts = [count[0] + 1, count[1] + 1];
    let mut heights = vec![data.height_low; posts[0] * posts[1]];
    let mut holes = vec![true; count[0] * count[1]];
    let finer = level.checked_sub(1).map(|finer| &data.levels[finer]);
    // A tile of the finer level covers this many cells of this level along a side.
    let covered = cells / STEP;
    for (at, maps) in tiles {
        let first = [0, 1].map(|axis| ((at[axis] - low[axis]) * cells) as usize);
        for (index, code) in maps.heights.iter().enumerate() {
            let (x, z) = (index % (cells as usize + 1), index / (cells as usize + 1));
            let post = (first[1] + z) * posts[0] + first[0] + x;
            heights[post] = data.height_low + f32::from(*code) * data.height_step;
        }
        for cell in 0..cells * cells {
            let inside = [cell % cells, cell / cells];
            let over = [0, 1].map(|axis| (at[axis] * cells + inside[axis]).div_euclid(covered));
            let is_finer = finer.is_some_and(|finer| finer.contains_key(&over));
            let x = first[0] + inside[0] as usize;
            let z = first[1] + inside[1] as usize;
            holes[z * count[0] + x] = is_finer;
        }
    }
    let spacing = data.spacing * (STEP.pow(level as u32)) as f32;
    let middle = [0, 1].map(|axis| {
        let first = (low[axis] * cells) as f32 * spacing;
        data.origin[axis] + first + count[axis] as f32 * spacing / 2.0
    });
    Some(LevelGrid {
        posts: [posts[0] as u32, posts[1] as u32],
        spacing,
        middle,
        heights,
        holes,
    })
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

/// Makes the colliders of a terrain, one entity for each level, and gives the entities.
/// The finest level has every `step`th of its posts ([`Terrain::collider_step`]).
///
/// [`Terrain::collider_step`]: super::Terrain::collider_step
pub(super) fn spawn(world: &mut World, data: &TerrainData, step: u32) -> Vec<Entity> {
    let mut grounds = Vec::new();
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
        grounds.push(world.spawn((place, collider)));
    }
    grounds
}
