//! Pictures in the world (REQ-RND-044, REQ-RND-045), and layers of tile maps (REQ-RND-065).

mod cost;
mod facing;
mod facing_cost;
mod many;
mod motion;
mod order;
mod parallax;
mod parallax_cost;
mod pictures;
mod place;
mod sheet;
mod stage;
mod tile_cost;
mod tiles;
mod together;

pub use stage::picture;
