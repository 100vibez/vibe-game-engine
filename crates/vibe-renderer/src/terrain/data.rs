//! A terrain as it is handed to the renderer: its tiles with their maps, and what is made
//! of them for the GPU.

use std::collections::BTreeMap;

use super::tiles::{TerrainTiles, TileOnGpu, STEP};

/// Posts of its neighbours that a tile holds around its own on the GPU, so that the slope
/// of the ground at a post on its border is taken from the same posts on both sides.
pub const APRON: i32 = 4;

/// A post of a terrain lies at most this many posts of the finest level from the origin,
/// along x and along z: 2 to the power of 24, as the reader of a folder has it. Further out
/// a number of 32 bits with a point does not tell two neighbouring posts apart, and the
/// sums of whole numbers of 32 bits that are made with the posts would not fit.
const FURTHEST_POST: i64 = 1 << 24;

/// The most tiles along a side of the rectangle around the tiles with a map of the road:
/// the table of these maps is a texture with a texel a tile, and every GPU that the engine
/// draws on has textures this wide.
const ROAD_TABLE: i64 = 2048;

/// The maps of one tile, each by rows: rows go to +z, columns to +x.
#[derive(Debug, Clone, PartialEq)]
pub struct TileMaps {
    /// The height of each post as a code.
    pub heights: Vec<u16>,
    /// The colour of the ground at each post as seen from far: red, green, blue and one
    /// byte that is not read, encoded as sRGB.
    pub colour: Vec<u8>,
    /// The distance from each post to the edge of the road in millimetres on the plan,
    /// below zero inside the paved part. Only for tiles of the finest level.
    pub road: Option<Vec<i16>>,
}

/// A terrain: one grid of posts at several spacings, in tiles.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainData {
    /// Where post (0, 0) is: x and z in the world, in metres.
    pub origin: [f32; 2],
    /// The distance between two posts of the finest level, in metres.
    pub spacing: f32,
    /// Cells along one side of a tile, at every level: a power of two.
    pub tile_cells: u32,
    /// The height of the code 0, in metres.
    pub height_low: f32,
    /// The height of one step of the code, in metres.
    pub height_step: f32,
    /// The tiles of each level, the finest first, each by its column and row in its level.
    /// A level has four times the spacing of the level before it.
    pub levels: Vec<BTreeMap<[i32; 2], TileMaps>>,
}

impl TerrainData {
    /// Posts along one side of a tile.
    #[must_use]
    pub fn posts(&self) -> u32 {
        self.tile_cells + 1
    }

    /// Whether the terrain can be drawn and stood on. A terrain that fails this is not
    /// drawn, and nothing is made of it: see [`Self::fault`].
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.fault().is_none()
    }

    /// Why the terrain cannot be drawn, or `None` for one that can: its tiles have a
    /// number of cells that is no power of two from 4 to 1024, its spacing is not above
    /// zero, it has no tile, a map does not have the numbers of its posts, a tile lies
    /// further from the origin than its posts can be counted, or the tiles with a map of
    /// the road lie too far apart for their table.
    #[must_use]
    pub fn fault(&self) -> Option<&'static str> {
        let cells = self.tile_cells;
        if !cells.is_power_of_two() || !(4..=1024).contains(&cells) {
            return Some("a tile does not have a power of two from 4 to 1024 cells a side");
        }
        // A spacing that is no number is not above zero either.
        let is_spaced = self.spacing > 0.0;
        if !is_spaced {
            return Some("the spacing of its posts is not above zero");
        }
        if self.levels.iter().all(BTreeMap::is_empty) {
            return Some("it has no tile");
        }
        let posts = (self.posts() * self.posts()) as usize;
        let whole = |maps: &TileMaps| {
            maps.heights.len() == posts
                && maps.colour.len() == posts * 4
                && maps.road.as_ref().is_none_or(|road| road.len() == posts)
        };
        if !self.levels.iter().flat_map(BTreeMap::values).all(whole) {
            return Some("a map does not fit its tiles");
        }
        if !self.is_within_reach() {
            return Some("a tile lies too far from the origin for its posts to be counted");
        }
        if !self.has_room_for_the_road_table() {
            return Some("the tiles with a map of the road lie too far apart");
        }
        None
    }

    /// Whether every post of every tile lies within [`FURTHEST_POST`] of the origin.
    fn is_within_reach(&self) -> bool {
        self.levels.iter().enumerate().all(|(level, tiles)| {
            // Posts of the finest level along a side of a tile of this level.
            let times = u32::try_from(level).ok();
            let times = times.and_then(|level| i64::from(STEP).checked_pow(level));
            let side = times.and_then(|times| times.checked_mul(i64::from(self.tile_cells)));
            let side = side.filter(|side| *side <= FURTHEST_POST);
            let reached = |at: i32| {
                side.is_some_and(|side| {
                    let first = i64::from(at) * side;
                    first >= -FURTHEST_POST && first + side <= FURTHEST_POST
                })
            };
            tiles.keys().all(|tile| tile.iter().all(|at| reached(*at)))
        })
    }

    /// Whether the rectangle around the tiles with a map of the road is no more than
    /// [`ROAD_TABLE`] tiles a side.
    fn has_room_for_the_road_table(&self) -> bool {
        let tiles = self.levels.first().into_iter().flatten();
        let with_road = tiles.filter(|(_, maps)| maps.road.is_some());
        let with_road: Vec<[i32; 2]> = with_road.map(|(at, _)| *at).collect();
        [0, 1].into_iter().all(|axis| {
            let along = with_road.iter().map(|at| i64::from(at[axis]));
            let (low, high) = (along.clone().min(), along.max());
            low.zip(high)
                .is_none_or(|(low, high)| high - low < ROAD_TABLE)
        })
    }

    /// The tiles in the order of their layers on the GPU: by level, then by row and column.
    pub fn in_layers(&self) -> impl Iterator<Item = (usize, [i32; 2], &TileMaps)> {
        let levels = self.levels.iter().enumerate();
        levels.flat_map(|(level, tiles)| tiles.iter().map(move |(at, maps)| (level, *at, maps)))
    }

    /// What the choice of the pieces needs to know of the tiles.
    #[must_use]
    pub fn tiles(&self) -> TerrainTiles {
        let mut levels = vec![BTreeMap::new(); self.levels.len()];
        for (layer, (level, at, maps)) in self.in_layers().enumerate() {
            let low = maps.heights.iter().copied().min().unwrap_or(0);
            let high = maps.heights.iter().copied().max().unwrap_or(0);
            let on_gpu = TileOnGpu {
                layer: layer as u32,
                low: self.height_low + f32::from(low) * self.height_step,
                high: self.height_low + f32::from(high) * self.height_step,
            };
            levels[level].insert(at, on_gpu);
        }
        TerrainTiles {
            origin: self.origin,
            spacing: self.spacing,
            tile_cells: self.tile_cells,
            levels,
        }
    }

    /// The code of a post of a level, counted in posts of that level from the origin, if a
    /// tile of the level holds it.
    fn code(&self, level: usize, post: [i32; 2]) -> Option<u16> {
        let cells = self.tile_cells as i32;
        let tiles = self.levels.get(level)?;
        // A post on a border of tiles is in both: either gives it.
        let tile = [post[0].div_euclid(cells), post[1].div_euclid(cells)];
        let before = [0, 1].map(|axis| tile[axis] - i32::from(post[axis].rem_euclid(cells) == 0));
        let candidates = [tile, [before[0], tile[1]], [tile[0], before[1]], before];
        candidates.iter().find_map(|at| {
            let maps = tiles.get(at)?;
            let inside = [post[0] - at[0] * cells, post[1] - at[1] * cells];
            let index = inside[1] * (cells + 1) + inside[0];
            maps.heights.get(index as usize).copied()
        })
    }

    /// The height at a place of a level, as a code with a fraction: from the level itself
    /// where it has the post, else from the levels above it, between their posts.
    fn code_near(&self, level: usize, post: [i32; 2]) -> Option<f32> {
        if let Some(code) = self.code(level, post) {
            return Some(f32::from(code));
        }
        let mut step = 1;
        for coarser in level + 1..self.levels.len() {
            step *= STEP;
            let first = [post[0].div_euclid(step), post[1].div_euclid(step)];
            let part = [0, 1].map(|axis| post[axis].rem_euclid(step) as f32 / step as f32);
            let at = |x: i32, z: i32| self.code(coarser, [first[0] + x, first[1] + z]);
            // On a line of posts the next line is not needed, and may not be there.
            let far_x = if part[0] > 0.0 { 1 } else { 0 };
            let far_z = if part[1] > 0.0 { 1 } else { 0 };
            let corners = (at(0, 0), at(far_x, 0), at(0, far_z), at(far_x, far_z));
            if let (Some(a), Some(b), Some(c), Some(d)) = corners {
                let [a, b, c, d] = [a, b, c, d].map(f32::from);
                let near = a + (b - a) * part[0];
                let far = c + (d - c) * part[0];
                return Some(near + (far - near) * part[1]);
            }
        }
        None
    }

    /// The heights of a tile with its apron, by rows: `posts + 2 * APRON` a side. A post of
    /// the apron comes from the neighbour of the same level, else from a coarser level
    /// between its posts, else it repeats the nearest post of the tile.
    ///
    /// # Panics
    ///
    /// When the terrain has no such tile.
    #[must_use]
    pub fn heights_with_apron(&self, level: usize, tile: [i32; 2]) -> Vec<u16> {
        let cells = self.tile_cells as i32;
        let maps = &self.levels[level][&tile];
        let own = |inside: [i32; 2]| {
            let [x, z] = inside.map(|at| at.clamp(0, cells));
            maps.heights[(z * (cells + 1) + x) as usize]
        };
        // The code of one post, counted from the first post of the tile.
        let code = |[x, z]: [i32; 2]| {
            if (0..=cells).contains(&x) && (0..=cells).contains(&z) {
                return own([x, z]);
            }
            let post = [tile[0] * cells + x, tile[1] * cells + z];
            let near = self.code_near(level, post);
            near.map_or(own([x, z]), |code| code.round() as u16)
        };
        let side = cells + 1 + 2 * APRON;
        let mut padded = Vec::with_capacity((side * side) as usize);
        let line = -APRON..=cells + APRON;
        let posts = line.clone().flat_map(|z| line.clone().map(move |x| [x, z]));
        padded.extend(posts.map(code));
        padded
    }
}

/// The smaller sizes of a square picture of four bytes a texel, each a half of the one
/// before it down to one texel, with the picture itself first. A texel of a smaller size is
/// the mean of the four under it, taken in linear light for a picture in sRGB.
#[must_use]
pub fn smaller_sizes(side: u32, picture: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let to_linear = |byte: u8| (f32::from(byte) / 255.0).powf(2.2);
    let to_byte = |linear: f32| (linear.powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8;
    let mut sizes = vec![(side, picture.to_vec())];
    while sizes[sizes.len() - 1].0 > 1 {
        let (from, source) = &sizes[sizes.len() - 1];
        let (from, to) = (*from as usize, (*from / 2) as usize);
        let mut smaller = Vec::with_capacity(to * to * 4);
        for texel in 0..to * to {
            let (x, z) = (texel % to * 2, texel / to * 2);
            for channel in 0..4 {
                let at = |x: usize, z: usize| to_linear(source[(z * from + x) * 4 + channel]);
                let mean = (at(x, z) + at(x + 1, z) + at(x, z + 1) + at(x + 1, z + 1)) / 4.0;
                smaller.push(to_byte(mean));
            }
        }
        sizes.push((to as u32, smaller));
    }
    sizes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tile of 16 cells a side, level, with a map of the road if `road`.
    fn tile(road: bool) -> TileMaps {
        TileMaps {
            heights: vec![0; 17 * 17],
            colour: vec![0; 17 * 17 * 4],
            road: road.then(|| vec![0; 17 * 17]),
        }
    }

    fn terrain(levels: Vec<BTreeMap<[i32; 2], TileMaps>>) -> TerrainData {
        TerrainData {
            origin: [0.0, 0.0],
            spacing: 0.5,
            tile_cells: 16,
            height_low: 0.0,
            height_step: 0.001,
            levels,
        }
    }

    /// The tiles `fine` under the tiles `wide`.
    fn two_levels(fine: &[[i32; 2]], wide: &[[i32; 2]], road: bool) -> TerrainData {
        let level = |tiles: &[[i32; 2]], road: bool| -> BTreeMap<[i32; 2], TileMaps> {
            tiles.iter().map(|at| (*at, tile(road))).collect()
        };
        terrain(vec![level(fine, road), level(wide, false)])
    }

    /// What cannot be drawn is not whole, so that nothing is made of it (the review of pull
    /// request 1730): a terrain without a tile was a texture of no layers, and the posts of
    /// a tile 134,217,728 tiles from the origin cannot be counted.
    #[test]
    fn a_terrain_without_a_tile_or_with_a_tile_too_far_is_not_whole() {
        assert!(two_levels(&[[0, 0]], &[[0, 0]], true).is_whole());
        assert!(two_levels(&[[-4, 7]], &[[-1, 1]], false).is_whole());
        assert!(!two_levels(&[], &[], false).is_whole(), "no tile");
        let far = two_levels(&[[134_217_728, 0]], &[[33_554_432, 0]], false);
        assert!(!far.is_whole(), "a tile too far from the origin");
        let far = two_levels(&[[0, -134_217_729]], &[[0, -33_554_433]], false);
        assert!(
            !far.is_whole(),
            "a tile too far from the origin, below zero"
        );
        let far = two_levels(&[], &[[0, i32::MIN]], false);
        assert!(!far.is_whole(), "a wide tile too far from the origin");
        assert_eq!(two_levels(&[], &[], false).fault(), Some("it has no tile"));
        // The tiles with a road 2,048 tiles apart: their table would be 2,049 texels wide.
        let wide = [[0, 0], [511, 0], [512, 0]];
        let roads = two_levels(&[[0, 0], [2047, 0]], &wide, true);
        assert_eq!(roads.fault(), None);
        let roads = two_levels(&[[0, 0], [2048, 0]], &wide, true);
        assert!(roads.fault().is_some_and(|fault| fault.contains("road")));
        assert!(two_levels(&[[0, 0], [2048, 0]], &wide, false).is_whole());
    }
}
