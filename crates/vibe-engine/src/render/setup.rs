//! Render setup and frame rendering using PassManager.
//!
//! This module provides `setup_renderer` which integrates the vibe-renderer
//! PassManager with vibe-engine's game loop.

use bevy_ecs::prelude::*;
use glam::Vec2;
use vibe_core::PendingResize;
use vibe_ui::draw::DrawList;

use crate::core::WindowHandle;

use super::extraction::extract_scene_data;
use super::overlay::DebugOverlay;
use super::state::RenderState;

/// Sets up the PassManager-based renderer for the Game builder.
///
/// This replaces `setup_auto_render` with a modular PassManager-based approach.
pub fn setup_renderer(app: &mut crate::core::App) {
    let mut render_initialized = false;

    app.set_render_callback(move |world| {
        // Initialize renderer on first frame
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                match RenderState::new(window_handle.window()) {
                    Ok(state) => {
                        world.insert_resource(state);
                        render_initialized = true;
                        log::info!("PassManager-based renderer initialized");
                    }
                    Err(e) => {
                        log::error!("Failed to initialize renderer: {}", e);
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
                if let Some(mut state) = world.get_resource_mut::<RenderState>() {
                    log::debug!("Handling resize to {}x{}", width, height);
                    state.context.resize(width, height);
                    state.resize(width, height);
                }
            }
            world.remove_resource::<PendingResize>();
        }

        // Render frame
        render_frame(world);
    });
}

/// Renders a frame using the PassManager-based pipeline.
fn render_frame(world: &mut World) {
    // Get render state and aspect ratio
    let aspect = {
        let Some(state) = world.get_resource::<RenderState>() else {
            return;
        };
        state.aspect_ratio()
    };

    // Extract all scene data from ECS in a single pass
    let scene_data = extract_scene_data(world, aspect);

    // Get delta time from time resource (or use default)
    let delta_time = world
        .get_resource::<vibe_core::Time>()
        .map(|t| t.delta_secs())
        .unwrap_or(0.016);

    // Get mutable render state, acquire surface texture, and prepare resources
    let Some(mut render_state) = world.get_resource_mut::<RenderState>() else {
        return;
    };

    let output = match render_state.context.get_current_texture() {
        Ok(output) => output,
        Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => return,
        Err(e) => {
            log::error!("Surface error: {:?}", e);
            return;
        }
    };

    let view = output
        .texture
        .create_view(&wgpu::TextureViewDescriptor::default());

    // Prepare PassResources for this frame with scene data
    let mut resources = render_state.prepare_resources(&view, &scene_data, delta_time);

    // Log entity count for debugging (only on first frame with entities)
    let entity_count = resources.draw_calls().len();
    if entity_count > 0 {
        log::debug!(
            "Rendering {} draw calls, {} directional lights, {} point lights",
            entity_count,
            scene_data.lighting.num_directional,
            scene_data.lighting.num_point,
        );
    }

    // Drop mutable borrow to re-acquire it later
    drop(render_state);

    // Execute PassManager to render the scene
    if let Some(mut render_state) = world.get_resource_mut::<RenderState>() {
        let device = render_state.context.device.clone();
        let queue = render_state.context.queue.clone();

        // Create command encoder for the frame
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Frame Encoder"),
        });

        // Execute all render passes (including TonemapPass which outputs to surface)
        if let Err(e) =
            render_state
                .pass_manager
                .execute(&device, &queue, &mut encoder, &mut resources)
        {
            log::warn!("PassManager execution error: {:?}", e);
        }

        // Submit commands (TonemapPass handles HDR -> surface conversion)
        queue.submit(std::iter::once(encoder.finish()));

        // Increment frame counter
        render_state.next_frame();
    }

    // Render debug overlay
    render_debug_overlay(world, &view);

    output.present();
}

/// Renders the debug overlay if there are any lines to display.
fn render_debug_overlay(world: &mut World, view: &wgpu::TextureView) {
    let overlay_lines: Option<Vec<String>> = world
        .get_resource::<DebugOverlay>()
        .filter(|d| !d.lines.is_empty())
        .map(|d| d.lines.clone());

    if let Some(lines) = overlay_lines {
        if let Some(mut render_state) = world.get_resource_mut::<RenderState>() {
            let device = render_state.context.device.clone();
            let queue = render_state.context.queue.clone();

            // Build draw list from debug overlay lines
            let mut draw_list = DrawList::new();
            let font_size = 16.0;
            let line_height = 20.0;
            let padding = 10.0;

            for (i, line) in lines.iter().enumerate() {
                let y = padding + (i as f32) * line_height;
                draw_list.text(
                    line.clone(),
                    Vec2::new(padding, y),
                    font_size,
                    vibe_ui::theme::Color::new(1.0, 1.0, 1.0, 1.0),
                );
            }

            // Prepare text renderer
            render_state
                .text_renderer
                .prepare(&device, &queue, &draw_list);

            // Create render pass for overlay
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Debug Overlay Encoder"),
            });

            {
                let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Debug Overlay Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load, // Don't clear, just overlay
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                // Render text
                if let Err(e) = render_state.text_renderer.render(&mut render_pass) {
                    log::warn!("Failed to render debug overlay: {:?}", e);
                }
            }

            queue.submit(std::iter::once(encoder.finish()));
        }
    }
}
