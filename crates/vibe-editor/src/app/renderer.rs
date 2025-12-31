//! 3D viewport rendering helpers.
//!
//! This module contains helper functions for 3D rendering operations.
//! The main rendering logic remains in `EditorApp::render()` but calls
//! these helpers for specific rendering tasks.

use super::RenderState;

/// Clears the screen with the editor background color.
pub fn clear_screen(
    render_state: &RenderState,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) {
    let _clear_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Clear Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: 0.118, // #1e1e1e - editor background
                    g: 0.118,
                    b: 0.118,
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &render_state.depth_view,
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

/// Renders the 3D viewport content (grid, entities, gizmo).
pub fn render_3d_viewport(
    render_state: &RenderState,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    viewport_bounds: &vibe_ui::widget::Rect,
    scale_factor: f32,
) {
    let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Viewport 3D Render Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &render_state.depth_view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });

    // Set viewport and scissor for the viewport panel area
    let scale = scale_factor;
    render_pass.set_viewport(
        viewport_bounds.x * scale,
        viewport_bounds.y * scale,
        viewport_bounds.width * scale,
        viewport_bounds.height * scale,
        0.0,
        1.0,
    );
    render_pass.set_scissor_rect(
        (viewport_bounds.x * scale) as u32,
        (viewport_bounds.y * scale) as u32,
        (viewport_bounds.width * scale) as u32,
        (viewport_bounds.height * scale) as u32,
    );

    // Render grid
    render_state.grid_renderer.render(&mut render_pass);

    // Render scene entities
    render_state.entity_renderer.render(&mut render_pass);

    // Render gizmo (on top of entities)
    render_state.gizmo_renderer.render(&mut render_pass);
}

/// Renders the UI layer.
pub fn render_ui(
    render_state: &mut RenderState,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) {
    let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Editor UI Render Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });

    // Render UI shapes
    render_state.ui_pipeline.render(&mut render_pass);

    // Render text
    render_state
        .text_renderer
        .render(&mut render_pass)
        .expect("Failed to render text");
}
