//! Auto-render system for scene-driven games.
//!
//! This module provides automatic rendering for entities with Mesh, Material,
//! and Transform components. It handles GPU initialization and renders all
//! visible entities each frame using PBR (Physically Based Rendering) lighting.
//!
//! # Module Structure
//!
//! - [`state`] - `AutoRenderState` resource and core state management
//! - [`gpu_init`] - GPU resource initialization
//! - [`render_loop`] - Main render loop logic
//! - [`extraction`] - Scene data extraction for rendering
//! - [`uniforms`] - GPU-compatible uniform buffer structures
//! - [`overlay`] - Debug overlay rendering

mod extraction;
mod gpu_init;
mod overlay;
mod render_loop;
mod state;
mod uniforms;

// Re-export public API
pub use overlay::DebugOverlay;
pub use render_loop::setup_auto_render;
pub use state::AutoRenderState;
