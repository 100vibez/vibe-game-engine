//! Terrains with the numbers of their posts, for the tests that read heights.

use std::collections::BTreeMap;

use crate::terrain::{TerrainData, TileMaps};

/// A terrain from the origin of the world with tiles of `cells` cells and posts 0.25 m
/// apart at its finest level: the tiles of each level, the finest first, and a height in
/// metres, from 0 to 65, for each post of the finest level. A post of a wider level has
/// the height of the finest post at its place.
pub(super) fn ground(
    cells: i32,
    levels: &[&[[i32; 2]]],
    height: fn([i32; 2]) -> f32,
) -> TerrainData {
    let posts = cells + 1;
    let maps = |level: usize, [i, j]: [i32; 2]| {
        let stride = 1 << (2 * level);
        let inside = (0..posts * posts).map(|n| [i * cells + n % posts, j * cells + n / posts]);
        let codes = inside.map(|post| (height(post.map(|at| at * stride)) * 1000.0).round() as u16);
        TileMaps {
            heights: codes.collect(),
            colour: vec![128; (posts * posts * 4) as usize],
            road: None,
        }
    };
    let level = |(level, tiles): (usize, &&[[i32; 2]])| {
        let tiles = tiles.iter().map(|tile| (*tile, maps(level, *tile)));
        tiles.collect::<BTreeMap<_, _>>()
    };
    TerrainData {
        origin: [0.0; 2],
        spacing: 0.25,
        tile_cells: cells as u32,
        height_low: 0.0,
        height_step: 0.001,
        levels: levels.iter().enumerate().map(level).collect(),
    }
}
