//! Auto-render system for scene-driven games.
//!
//! This module provides automatic rendering for entities with Mesh, Material,
//! and Transform components. It handles GPU initialization and renders all
//! visible entities each frame using PBR (Physically Based Rendering) lighting.
//!
//! # Module Structure
//!
//! - [`state`] - `AutoRenderState` resource and GPU uniform structures
//! - [`extraction`] - ECS data extraction for cameras, lights, and meshes
//! - [`gpu_init`] - GPU device/surface creation and resource initialization
//! - [`render_loop`] - Main frame rendering logic (shadow, skybox, PBR, post-process)
//! - [`overlay`] - Debug text overlay rendering

mod extraction;
mod gpu_init;
mod overlay;
mod render_loop;
mod state;
mod uniforms;

// Re-export public types
pub use overlay::DebugOverlay;
pub use state::AutoRenderState;

use crate::core::WindowHandle;
use vibe_core::PendingResize;

/// Sets up the auto-render callback for the Game builder.
pub fn setup_auto_render(app: &mut crate::core::App) {
    let mut render_initialized = false;

    app.set_render_callback(move |world| {
        // Initialize renderer on first frame
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                match AutoRenderState::new(window_handle.window()) {
                    Ok(state) => {
                        world.insert_resource(state);
                        render_initialized = true;
                        log::info!("Auto-render initialized with PBR lighting");
                    }
                    Err(e) => {
                        log::error!("Failed to initialize auto-render: {e}");
                        return;
                    }
                }
            }
            return;
        }

        // Handle resize from window events
        if let Some(pending_resize) = world.get_resource::<PendingResize>().copied() {
            let (width, height) = (pending_resize.0, pending_resize.1);
            if width > 0 && height > 0 {
                if let Some(mut state) = world.get_resource_mut::<AutoRenderState>() {
                    log::debug!("Handling resize to {width}x{height}");
                    state.context.resize(width, height);
                    state.resize(width, height);
                }
            }
            world.remove_resource::<PendingResize>();
        }

        // Render frame
        render_loop::render_frame(world);
    });
}

// Note: GPU indirect rendering is available via the `render_scene_indirect_internal` function
// but is currently disabled due to complexity. The per-object rendering path is used instead.
// When GPU rendering is fully integrated, this function can be called from render_frame.
