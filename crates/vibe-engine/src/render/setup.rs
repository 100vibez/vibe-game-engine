//! Render setup and frame rendering using the render graph.
//!
//! This module provides `setup_renderer` which integrates the vibe-renderer
//! render graph executor with vibe-engine's game loop.

use super::capture::{capture_surface_texture, RenderCaptureRequest};
use super::RenderPipelineConfigResource;
use bevy_ecs::prelude::*;
use glam::Vec2;
use vibe_core::PendingResize;
use vibe_ui::draw::DrawList;

use crate::core::WindowHandle;

use super::extraction::extract_scene_data;
use super::overlay::DebugOverlay;
use super::state::RenderState;

/// Sets up the render graph-based renderer for the Game builder.
///
/// This replaces `setup_auto_render` with a modular render graph approach.
pub fn setup_renderer(app: &mut crate::core::App) {
    let mut render_initialized = false;
    if let Some(request) = RenderCaptureRequest::from_env() {
        app.insert_resource(request);
    }

    app.set_render_callback(move |world| {
        // Initialize renderer on first frame
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                let config = world
                    .get_resource::<RenderPipelineConfigResource>()
                    .cloned()
                    .unwrap_or_default();
                match RenderState::new(window_handle.window(), config.0) {
                    Ok(state) => {
                        world.insert_resource(state);
                        render_initialized = true;
                        log::info!("RenderGraph-based renderer initialized");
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

/// Renders a frame using the render graph pipeline.
fn render_frame(world: &mut World) {
    // Get render state and aspect ratio
    let aspect = {
        let Some(state) = world.get_resource::<RenderState>() else {
            return;
        };
        state.aspect_ratio()
    };

    let pipeline_config = world
        .get_resource::<RenderPipelineConfigResource>()
        .cloned();

    let overlay_lines: Option<Vec<String>> = world
        .get_resource::<DebugOverlay>()
        .filter(|d| !d.lines.is_empty())
        .map(|d| d.lines.clone());

    let scene_data = extract_scene_data(world, aspect);
    let delta_time = world
        .get_resource::<vibe_core::Time>()
        .map(|t| t.delta_secs())
        .unwrap_or(0.016);

    let capture_request = world.get_resource::<RenderCaptureRequest>().cloned();

    // Get mutable render state, acquire surface texture, and prepare resources
    let Some(mut render_state) = world.get_resource_mut::<RenderState>() else {
        return;
    };

    if let Some(config) = pipeline_config {
        if render_state.update_pipeline_config(config.0) {
            render_state.rebuild_pipeline();
        }
    }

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

    if let Err(err) = render_state.render_graph_frame(&view, &scene_data, delta_time) {
        log::warn!("Render graph execution error: {}", err);
    }

    // Render debug overlay
    if let Some(lines) = overlay_lines {
        render_debug_overlay(&mut render_state, &view, &lines);
    }

    let mut capture_completed = false;
    if let Some(request) = capture_request {
        if request.should_capture(render_state.frame_index()) {
            let (width, height) = render_state.dimensions();
            let format = render_state.context.surface_format();
            match capture_surface_texture(
                &render_state.context.device,
                &render_state.context.queue,
                &output.texture,
                format,
                width,
                height,
                &request.path,
            ) {
                Ok(()) => {
                    log::info!(
                        "Captured frame {} -> {:?}",
                        render_state.frame_index(),
                        request.path
                    );
                    capture_completed = true;
                }
                Err(err) => {
                    log::error!(
                        "Failed to capture frame {}: {}",
                        render_state.frame_index(),
                        err
                    );
                }
            }
        }
    }

    output.present();
    render_state.next_frame();

    drop(render_state);
    if capture_completed {
        if let Some(mut resource) = world.get_resource_mut::<RenderCaptureRequest>() {
            resource.captured = true;
        }
    }
}

/// Renders the debug overlay if there are any lines to display.
fn render_debug_overlay(
    render_state: &mut RenderState,
    view: &wgpu::TextureView,
    lines: &[String],
) {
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
