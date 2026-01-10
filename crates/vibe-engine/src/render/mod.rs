//! Rendering infrastructure for vibe-engine using PassManager.
//!
//! This module provides the main rendering integration between vibe-engine's ECS
//! and vibe-renderer's PassManager-based rendering pipeline.

mod extraction;
mod overlay;
mod setup;
mod state;

pub use overlay::DebugOverlay;
pub use setup::setup_renderer;
pub use state::RenderState;

// Re-export extraction utilities for internal use
pub(crate) use extraction::{extract_scene_data, CameraData, ExtractedSceneData};
