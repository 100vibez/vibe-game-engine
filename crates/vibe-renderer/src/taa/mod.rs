//! Moves the samples of each frame to another place inside of the pixels, for temporal
//! anti-aliasing. The frames are mixed by [`TemporalPass`](crate::pass::TemporalPass).

mod jitter;
mod scene;

pub use jitter::{
    apply_jitter_to_projection, get_jitter_offset, halton, sample_place, SAMPLE_PLACES,
};
pub use scene::SceneSmoothing;
