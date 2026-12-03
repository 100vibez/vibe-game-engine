//! Rendering infrastructure for vibe-engine using the render graph.
//!
//! This module provides the main rendering integration between vibe-engine's ECS
//! and vibe-renderer's render graph pipeline.

mod camera_controls;
mod capture;
mod config;
mod extraction;
mod headless;
mod mesh_cache;
mod model;
mod overlay;
mod setup;
mod state;
mod texture_upload;

pub use camera_controls::{FlyCameraPlugin, FlyCameraSettings};
pub use capture::RenderCaptureRequest;
pub use config::RenderPipelineConfigResource;
pub use headless::HeadlessRenderer;
pub use overlay::DebugOverlay;
pub use setup::setup_renderer;
pub use state::RenderState;
