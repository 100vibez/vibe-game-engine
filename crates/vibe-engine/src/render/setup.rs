//! Render setup and frame rendering using PassManager.
//!
//! This module provides `setup_renderer` which integrates the vibe-renderer
//! PassManager with vibe-engine's game loop.

use bevy_ecs::prelude::*;
use glam::Vec2;
use vibe_core::PendingResize;
use vibe_ui::draw::DrawList;

use crate::core::WindowHandle;

use super::extraction::{
    build_lighting_uniform, collect_camera_data, collect_lights, collect_renderable_entities,
    get_skybox_intensity,
};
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

    // Collect camera data
    let camera_data = collect_camera_data(world, aspect);

    // Collect lights from the world
    let lights = collect_lights(world);
    let _lighting_uniform = build_lighting_uniform(&lights);

    // Collect renderable entities
    let entities = collect_renderable_entities(world);

    // Check if there's a skybox in the scene
    let _skybox_intensity = get_skybox_intensity(world);

    // Get the surface texture
    let Some(render_state) = world.get_resource::<RenderState>() else {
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

    // Drop render_state borrow to allow mutable access later
    drop(render_state);

    // Prepare PassResources for this frame
    let Some(render_state) = world.get_resource::<RenderState>() else {
        return;
    };
    let resources = render_state.prepare_resources(&view);

    // For now, render a clear frame to test the basic pipeline
    // TODO: Full mesh rendering will be added when OpaquePass is complete
    render_clear_frame(world, &view, &camera_data);

    // Log entity count for debugging
    if !entities.is_empty() {
        log::debug!(
            "Frame rendered with {} entities (mesh rendering pending)",
            entities.len()
        );
    }

    // Render debug overlay
    render_debug_overlay(world, &view);

    // Increment frame counter
    if let Some(mut state) = world.get_resource_mut::<RenderState>() {
        state.next_frame();
    }

    // Consume resources (avoid unused warning)
    let _ = resources;

    output.present();
}

/// Renders a cleared frame to the HDR target and then to the surface.
fn render_clear_frame(
    world: &mut World,
    view: &wgpu::TextureView,
    _camera_data: &super::extraction::CameraData,
) {
    let Some(render_state) = world.get_resource::<RenderState>() else {
        return;
    };

    let device = &render_state.context.device;
    let queue = &render_state.context.queue;

    // Create command encoder
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Render Clear Encoder"),
    });

    // Clear the HDR target
    {
        let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Clear HDR Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &render_state.hdr_target.view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.15,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &render_state.hdr_target.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    // Copy HDR to surface (simple blit for now)
    // TODO: Use PassManager's tonemapping pass
    {
        let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Copy to Surface Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.15,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    queue.submit(std::iter::once(encoder.finish()));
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
