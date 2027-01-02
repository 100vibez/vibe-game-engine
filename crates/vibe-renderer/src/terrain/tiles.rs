//! What the drawing knows of a terrain: where its tiles are and what they hold.

use std::collections::BTreeMap;

/// Each level has this many times the spacing of the level below it.
pub const STEP: i32 = 4;

/// One tile as the GPU holds it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileOnGpu {
    /// The layer of the tile in the array of heights.
    pub layer: u32,
    /// The lowest height in the tile, in metres. For a terrain on the GPU also the lowest
    /// in the finer tiles under it ([`TerrainTiles::bounded_by_finer`]).
    pub low: f32,
    /// The highest height in the tile, in metres, in the same way.
    pub high: f32,
}

/// The tiles of a terrain, by level. Places are counted in posts of the finest level from
/// the origin of the terrain.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainTiles {
    /// Where post (0, 0) is: x and z in the world, in metres.
    pub origin: [f32; 2],
    /// The distance between two posts of the finest level, in metres.
    pub spacing: f32,
    /// Cells along one side of a tile, at every level: a power of two.
    pub tile_cells: u32,
    /// The tiles of each level, the finest first, each by its column and row in its level.
    pub levels: Vec<BTreeMap<[i32; 2], TileOnGpu>>,
}

impl TerrainTiles {
    /// The length of a side of a tile of a level, in posts of the finest level.
    #[must_use]
    pub fn tile_posts(&self, level: usize) -> i32 {
        (self.tile_cells as i32) << (2 * level)
    }

    /// The tile of a level that holds a place, given in posts of the finest level.
    #[must_use]
    pub fn tile_at(&self, level: usize, post: [i32; 2]) -> Option<([i32; 2], TileOnGpu)> {
        let size = self.tile_posts(level);
        let tile = [post[0].div_euclid(size), post[1].div_euclid(size)];
        let found = self.levels.get(level)?.get(&tile)?;
        Some((tile, *found))
    }

    /// The finest ring that the picture can have in a square of `side` posts at `post`, which a
    /// piece that reads `level` covers: 0 where the next finer level has a tile in it, and else
    /// the finest that reads this level, however near the eye is. A level has tiles only where
    /// the next wider one has, so no other level is asked.
    #[must_use]
    pub(crate) fn finest_ring_in(&self, post: [i32; 2], side: i32, level: u32) -> u32 {
        let Some(finer) = level.checked_sub(1) else {
            return 0;
        };
        let size = self.tile_posts(finer as usize);
        let [low, high] = [0, side - 1].map(|to| post.map(|at| (at + to).div_euclid(size)));
        let mut all = (low[0]..=high[0]).flat_map(|i| (low[1]..=high[1]).map(move |j| [i, j]));
        let tiles = self.levels.get(finer as usize);
        if tiles.is_some_and(|tiles| all.any(|tile| tiles.contains_key(&tile))) {
            return 0;
        }
        2 * level
    }

    /// The same tiles, each with the lowest and the highest height of the finer tiles under
    /// it in its own. A post of a finer level that no wider level has can lie outside the
    /// heights of the wider tile; a piece of the wider tile that is rejected because it
    /// cannot be seen stands for all that is drawn in its place, so its heights must hold
    /// theirs. Made once for a terrain, not for a frame.
    #[must_use]
    pub fn bounded_by_finer(mut self) -> Self {
        // From the finest level up, so that a tile holds all the levels under it.
        for level in 1..self.levels.len() {
            self.bound_by(level - 1);
        }
        self
    }

    /// Takes the heights of the tiles of a level into those of the tiles over them.
    fn bound_by(&mut self, level: usize) {
        let (finer, wider) = self.levels.split_at_mut(level + 1);
        for (at, tile) in &finer[level] {
            let over = [at[0].div_euclid(STEP), at[1].div_euclid(STEP)];
            if let Some(wider) = wider[0].get_mut(&over) {
                wider.low = wider.low.min(tile.low);
                wider.high = wider.high.max(tile.high);
            }
        }
    }

    /// The box of every tile in the world: its corner of lowest and of highest x, y, z.
    pub fn boxes(&self) -> impl Iterator<Item = ([f32; 3], [f32; 3])> + '_ {
        self.levels
            .iter()
            .enumerate()
            .flat_map(move |(level, tiles)| {
                let size = self.tile_posts(level);
                tiles.iter().map(move |(at, tile)| {
                    let low = self.place([at[0] * size, at[1] * size]);
                    let high = self.place([(at[0] + 1) * size, (at[1] + 1) * size]);
                    ([low[0], tile.low, low[1]], [high[0], tile.high, high[1]])
                })
            })
    }

    /// The place of a post in the world: x and z, in metres.
    #[must_use]
    pub fn place(&self, post: [i32; 2]) -> [f32; 2] {
        [
            self.origin[0] + post[0] as f32 * self.spacing,
            self.origin[1] + post[1] as f32 * self.spacing,
        ]
    }
}
