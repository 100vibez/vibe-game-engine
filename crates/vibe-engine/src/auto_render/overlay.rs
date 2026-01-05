//! Debug overlay for displaying runtime information on screen.
//!
//! This module provides a simple text overlay for debugging purposes.

use bevy_ecs::prelude::*;
use glam::Vec2;
use vibe_ui::draw::DrawList;

use super::state::AutoRenderState;

/// Debug overlay for displaying runtime information on screen.
///
/// Add lines of text to display in the top-left corner of the screen.
/// The overlay is rendered after post-processing.
#[derive(Resource, Default)]
pub struct DebugOverlay {
    /// Lines of text to display.
    pub lines: Vec<String>,
}

impl DebugOverlay {
    /// Creates an empty debug overlay.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all lines.
    pub fn clear(&mut self) {
        self.lines.clear();
    }

    /// Adds a line of text.
    pub fn add_line(&mut self, text: impl Into<String>) {
        self.lines.push(text.into());
    }

    /// Sets a line at the given index, extending the list if needed.
    pub fn set_line(&mut self, index: usize, text: impl Into<String>) {
        let text = text.into();
        if index >= self.lines.len() {
            self.lines.resize(index + 1, String::new());
        }
        self.lines[index] = text;
    }
}

/// Renders the debug overlay if there are any lines to display.
pub(crate) fn render_debug_overlay(world: &mut World, view: &wgpu::TextureView) {
    // Get overlay lines
    let overlay_lines: Option<Vec<String>> = world
        .get_resource::<DebugOverlay>()
        .filter(|d| !d.lines.is_empty())
        .map(|d| d.lines.clone());

    let Some(lines) = overlay_lines else {
        return;
    };

    let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() else {
        return;
    };

    let device = render_state.context.device.clone();
    let queue = render_state.context.queue.clone();

    // Build draw list from debug overlay lines
    let mut draw_list = DrawList::new();
    let font_size = 16.0;
    let line_height = 20.0;
    let padding = 10.0;

    for (i, line) in lines.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)] // i is small index
        let y = padding + (i as f32) * line_height;
        draw_list.text(
            line.clone(),
            Vec2::new(padding, y),
            font_size,
            vibe_ui::theme::Color::new(0.0, 0.0, 0.0, 1.0), // Black for contrast
        );
    }

    // Prepare text renderer (ensure scale factor is set for HiDPI)
    let scale_factor = render_state.scale_factor;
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
            log::warn!("Failed to render debug overlay: {e:?}");
        }
    }

    queue.submit(std::iter::once(encoder.finish()));
}
