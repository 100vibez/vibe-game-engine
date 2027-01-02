//! Ground from a grid of heights, as it lies in a folder of files (REQ-ASSET-045,
//! `docs/decisions/ADR-0230-ground-from-a-grid-of-heights.md`).
//!
//! A terrain is one grid of posts over the plane of x and z, given at several spacings.
//! Every level is cut into square tiles of the same number of cells; a tile of a level
//! covers four by four tiles of the level below it, and the coarsest level covers
//! everything. A map is an array of posts by rows: rows go to +z and columns to +x, and
//! the last row and column of a tile are the first of its neighbours.
//!
//! This module reads the header and the tiles. It draws nothing and knows no GPU.

mod folder;
mod header;
mod places;
mod tile;

#[cfg(test)]
mod tests;

pub use folder::{Terrain, TerrainTile, HEADER_FILE};
pub use header::{TerrainHeader, TerrainLayer, TerrainLevel, TileAt};
pub use places::OnePlace;
pub use tile::{HeightTile, RoadTile, HOLE};

/// Why a terrain cannot be read.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TerrainError {
    /// The header is not the JSON that a terrain has.
    #[error("the header of the terrain cannot be read: {0}")]
    Header(String),
    /// The header is of a version that this reader does not know.
    #[error("the terrain is of version {0}, and this reader knows version 1")]
    Version(u32),
    /// A number of the header cannot be: the message names it.
    #[error("the header of the terrain is wrong: {0}")]
    Number(&'static str),
    /// A level does not have four times the spacing of the level below it.
    #[error("level {level} of the terrain has the spacing {spacing}, and four times the level below it is {wanted}")]
    Spacing {
        /// The level, counted from the finest.
        level: usize,
        /// Its spacing, in metres.
        spacing: f64,
        /// The spacing that it must have.
        wanted: f64,
    },
    /// A tile is named twice in its level.
    #[error("tile {tile:?} of level {level} of the terrain is named twice")]
    Twice {
        /// The level, counted from the finest.
        level: usize,
        /// The tile.
        tile: [i32; 2],
    },
    /// A tile has no tile of the next level over it, so far away nothing could be drawn there.
    #[error("tile {tile:?} of level {level} of the terrain has no tile of the next level over it")]
    NoCoarserTile {
        /// The level, counted from the finest.
        level: usize,
        /// The tile.
        tile: [i32; 2],
    },
    /// A tile lies too far from the origin for its posts to be counted.
    #[error(
        "tile {tile:?} of level {level} of the terrain lies more than {} posts of the finest level from the origin",
        header::FURTHEST_POST
    )]
    TooFar {
        /// The level, counted from the finest.
        level: usize,
        /// The tile.
        tile: [i32; 2],
    },
    /// Two posts that lie side by side in a tile have one place in numbers of 32 bits.
    #[error(
        "two posts side by side along {axis} in tile {tile:?} of level {level} of the terrain have one place in 32 bits: {cause}"
    )]
    OnePlace {
        /// The level, counted from the finest.
        level: usize,
        /// The tile.
        tile: [i32; 2],
        /// The axis of the world along which they lie: `x` or `z`.
        axis: &'static str,
        /// Which step of their arithmetic loses them, with what helps.
        cause: OnePlace,
    },
    /// A map of the road is named twice for one tile.
    #[error("the road names tile {0:?} twice")]
    RoadTwice([i32; 2]),
    /// A map of the road is named for a tile that the finest level does not have.
    #[error(
        "the road has a map for tile {0:?}, which the finest level of the terrain does not have"
    )]
    RoadWithoutGround([i32; 2]),
    /// A file of a tile does not have the bytes of its posts.
    #[error("a tile of {posts} by {posts} posts has {wanted} bytes, and the file has {found}")]
    Size {
        /// Posts along one side of a tile.
        posts: u32,
        /// The bytes that such a tile has.
        wanted: usize,
        /// The bytes of the file.
        found: usize,
    },
    /// A file that the header names cannot be read.
    #[error("the file {path} of the terrain cannot be read: {reason}")]
    File {
        /// The file, in the folder of the terrain.
        path: std::path::PathBuf,
        /// Why.
        reason: String,
    },
}
