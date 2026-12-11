//! Audio for Vibe. Nothing is implemented yet: the crate holds the empty [`AudioEngine`]
//! type and plays no sound.
//!
//! Planned: playback of sound effects, streamed music, volume and pitch, and sound placed
//! in 3D.

// Placeholder module declarations (to be implemented)
// mod context;
// mod source;
// mod emitter;
// mod listener;

/// Version information for the audio crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Placeholder struct to ensure the crate compiles.
pub struct AudioEngine;

impl AudioEngine {
    /// Creates a new audio engine instance.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Compiles the code samples of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
