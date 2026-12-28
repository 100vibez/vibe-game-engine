//! How much of the sky a place sees, and in which direction (REQ-RND-156, ADR-0227).
//!
//! The world is divided into blocks of cells. A block follows from the triangles in and around
//! it alone, so it can be made when a pack is built, or on a worker thread while a game runs.

mod block;
mod keeper;
mod makers;
mod occluders;
mod window;

pub use block::{BlockPlace, OpenBlock, BLOCK_CELLS, REACH};
pub use occluders::{Occluder, Occluders};
pub use window::{Window, WINDOW_BLOCKS};
