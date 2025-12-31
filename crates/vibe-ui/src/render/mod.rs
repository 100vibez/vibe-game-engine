//! Rendering infrastructure for vibe-ui.
//!
//! This module contains the GPU rendering pipeline for drawing UI elements.

pub mod pipeline;
pub mod text;

pub use pipeline::{UiPipeline, UiVertex};
pub use text::TextRenderer;
