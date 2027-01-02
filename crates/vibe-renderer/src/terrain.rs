//! Ground from a grid of heights (REQ-RND-161,
//! `docs/decisions/ADR-0230-ground-from-a-grid-of-heights.md`).
//!
//! The ground is one grid of posts, given at several spacings in tiles
//! ([`TerrainTiles`]). It is drawn as square pieces of one small grid of triangles
//! ([`Piece`]): near the camera a piece covers little ground with posts close together,
//! and with each doubling of the distance a piece covers twice as much with posts twice as
//! far apart. Towards the far side of its ring every second post of a piece moves onto the
//! line between its neighbours, so that it is the shape of the next ring where it meets it
//! ([`morph`]). Nothing is cut or stitched: two pieces that meet have the same posts along
//! their border.

mod data;
mod draw;
mod gpu;
mod maps;
mod pieces;
mod sun;
mod tiles;

#[cfg(test)]
mod tests;

/// The terrain of a frame and how finely it is drawn.
#[derive(Debug, Clone)]
pub struct TerrainFrame {
    /// The terrain, with the pieces of the camera set for this frame.
    pub on_gpu: std::sync::Arc<TerrainOnGpu>,
    /// How finely it is drawn.
    pub detail: Detail,
    /// The place of the eye on the plan that the pieces of the camera were chosen for.
    pub eye: [f32; 2],
}

pub use data::{smaller_sizes, TerrainData, TileMaps, APRON};
pub(crate) use draw::{gbuffer_pipeline, shadow_pipeline};
pub use gpu::{grid_triangles, terrain_layout, TerrainOnGpu, TerrainView};
pub use pieces::{corner, morph, pieces, pieces_of_ring, ring_across, Detail, Piece, MORPH_PART};
pub use tiles::{TerrainTiles, TileOnGpu, STEP};
