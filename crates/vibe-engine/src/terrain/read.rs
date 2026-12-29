//! A terrain as it was read from its folder, in the form that the renderer takes.

use std::collections::BTreeMap;

use vibe_assets::terrain::Terrain;
use vibe_renderer::terrain::{TerrainData, TileMaps};

/// The terrain for the renderer.
pub(super) fn for_renderer(terrain: &Terrain) -> TerrainData {
    let header = &terrain.header;
    let mut levels = vec![BTreeMap::new(); header.levels.len()];
    for tile in &terrain.tiles {
        let maps = TileMaps {
            heights: tile.heights.codes().to_vec(),
            colour: tile.colour.clone(),
            road: tile.road.as_ref().map(|road| road.millimetres().to_vec()),
        };
        levels[tile.at.level].insert(tile.at.tile, maps);
    }
    let spacing = header.levels.first().map_or(1.0, |level| level.spacing);
    TerrainData {
        origin: header.origin.map(|at| at as f32),
        spacing: spacing as f32,
        tile_cells: header.tile_cells,
        height_low: header.height_min,
        height_step: header.height_step(),
        levels,
    }
}
