//! Render setup and frame rendering using the render graph.
//!
//! This module provides `setup_renderer` which integrates the vibe-renderer
//! render graph executor with vibe-engine's game loop.

use super::capture::{capture_surface_texture, RenderCaptureRequest};
use super::{RenderPipelineConfigResource, TextureSettings};
use vibe_core::ecs::World;
use vibe_core::{PendingResize, Phase};

use crate::core::WindowHandle;

use super::extraction::extract_scene_data;
use super::overlay::{draw_lines, DebugOverlay};
use super::state::RenderState;

/// Time of a frame while the window is hidden.
const HIDDEN_FRAME: std::time::Duration = std::time::Duration::from_millis(10);

/// Sets up the render graph-based renderer for the Game builder.
///
/// This replaces `setup_auto_render` with a modular render graph approach.
pub fn setup_renderer(app: &mut crate::core::App) {
    let mut render_initialized = false;
    if let Some(request) = RenderCaptureRequest::from_env() {
        app.insert_resource(request);
    }

    app.add_system_in(Phase::Draw, move |world: &mut World| {
        // Initialize renderer on first frame
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                let config = world
                    .get_resource::<RenderPipelineConfigResource>()
                    .cloned()
                    .unwrap_or_default();
                let textures = world
                    .get_resource::<TextureSettings>()
                    .cloned()
                    .unwrap_or_default();
                match RenderState::new(window_handle.window(), config.0, &textures) {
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

    // Read every frame, as the window can move to another display.
    let scale_factor = world
        .get_resource::<WindowHandle>()
        .map_or(1.0, |handle| handle.window().scale_factor() as f32);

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
        Err(vibe_renderer::SurfaceError::Lost | vibe_renderer::SurfaceError::Outdated) => return,
        Err(vibe_renderer::SurfaceError::Occluded) => {
            // Nobody sees the window. The display does not slow the game down now, so this
            // keeps it from using a whole processor core.
            std::thread::sleep(HIDDEN_FRAME);
            return;
        }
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
        render_debug_overlay(&mut render_state, &view, &lines, scale_factor);
    }

    let mut capture_completed = false;
    if let Some(request) = capture_request {
        if request.should_capture(render_state.frame_index()) {
            match capture_surface_texture(
                &render_state.context.device,
                &render_state.context.queue,
                &output.texture,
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

    render_state.context.queue.present(output);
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
    scale_factor: f32,
) {
    let device = render_state.context.device.clone();
    let queue = render_state.context.queue.clone();

    let draw_list = draw_lines(lines);

    // Prepare text renderer
    render_state.text_renderer.set_scale_factor(scale_factor);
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

    // Let go of glyphs that were not drawn. Without this the glyph atlas fills up.
    render_state.text_renderer.trim();
}
