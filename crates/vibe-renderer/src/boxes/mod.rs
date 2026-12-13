//! Boxes on the screen: the panels and buttons of menus (REQ-UI-005,
//! `docs/decisions/ADR-0029-game-ui.md`).
//!
//! A box is one quad, with a colour, round corners and a border. The boxes of a frame are
//! sent to the GPU in one buffer, in parts, so that the texts of a menu can be drawn between
//! the boxes of two menus. The GPU objects are made once; the counters show it
//! ([`BoxCounters`]).

mod pipeline;

use std::ops::Range;

use self::pipeline::{BoxInstance, BoxPipeline};
use crate::work::prelude::*;

/// A line along the inside of the edge of a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxBorder {
    /// The width, in pixels.
    pub width: f32,
    /// The colour, linear RGBA.
    pub color: [f32; 4],
}

/// A box to draw, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxDraw {
    /// The top left corner and the size, in pixels from the top left corner of the target.
    pub rect: [f32; 4],
    /// The colour inside, linear RGBA.
    pub color: [f32; 4],
    /// A border, or none.
    pub border: Option<BoxBorder>,
    /// The radius of the corners, in pixels. Zero for square corners.
    pub corner: f32,
}

/// What drawing boxes has cost, counted since the [`ScreenBoxes`] was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoxCounters {
    /// GPU objects made: pipeline, buffers and the like.
    pub gpu_objects_created: u64,
    /// How often the boxes were sent to the GPU.
    pub uploads: u64,
    /// Boxes drawn in the last prepared frame.
    pub boxes_drawn: u64,
}

/// Draws boxes on a render target.
///
/// Each time the boxes change: [`Self::prepare`] with all of them, in parts. Each frame:
/// [`Self::draw_part`] inside a render pass, for each part.
pub struct ScreenBoxes {
    pipeline: BoxPipeline,
    instances: Option<wgpu::Buffer>,
    /// The instances of each part.
    parts: Vec<Range<u32>>,
    counters: BoxCounters,
}

impl ScreenBoxes {
    /// Makes the GPU objects for drawing boxes on targets of `format`.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            pipeline: BoxPipeline::new(device, format),
            instances: None,
            parts: Vec::new(),
            counters: BoxCounters {
                gpu_objects_created: BoxPipeline::OBJECTS,
                ..BoxCounters::default()
            },
        }
    }

    /// The counters.
    #[must_use]
    pub fn counters(&self) -> BoxCounters {
        self.counters
    }

    /// Sends the boxes of a frame to the GPU, for a target of `target` pixels, in place of
    /// those before. Each part can be drawn alone with [`Self::draw_part`].
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: [u32; 2],
        parts: &[&[BoxDraw]],
    ) {
        self.parts.clear();
        let mut instances = Vec::new();
        for part in parts {
            let start = instances.len() as u32;
            instances.extend(part.iter().filter(is_seen).map(BoxInstance::new));
            self.parts.push(start..instances.len() as u32);
        }
        self.counters.boxes_drawn = instances.len() as u64;
        self.counters.uploads += 1;
        let screen = [target[0].max(1) as f32, target[1].max(1) as f32, 0.0, 0.0];
        queue.upload_buffer(&self.pipeline.screen, 0, bytemuck::bytes_of(&screen));
        if instances.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&instances);
        let buffer = self.instance_buffer(device, bytes.len() as u64);
        queue.upload_buffer(buffer, 0, bytes);
    }

    /// The number of parts that were prepared.
    #[must_use]
    pub fn parts(&self) -> usize {
        self.parts.len()
    }

    /// Draws one part of the prepared boxes in a render pass whose target has the format
    /// given to [`Self::new`]. A part that was not prepared draws nothing.
    pub fn draw_part(&self, pass: &mut wgpu::RenderPass<'_>, part: usize) {
        let (Some(instances), Some(range)) = (&self.instances, self.parts.get(part)) else {
            return;
        };
        if range.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline.pipeline);
        pass.set_bind_group(0, &self.pipeline.bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.draw_counted(0..6, range.clone());
    }

    /// The buffer of box instances, made larger when it is too small.
    fn instance_buffer(&mut self, device: &wgpu::Device, bytes: u64) -> &wgpu::Buffer {
        let too_small = self.instances.as_ref().is_none_or(|b| b.size() < bytes);
        if too_small {
            self.counters.gpu_objects_created += 1;
            self.instances = Some(device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Screen Boxes"),
                size: bytes.next_power_of_two().max(1024),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        self.instances.as_ref().expect("made above")
    }
}

/// Whether a box covers any pixel: it has a size, and a colour or a border that can be seen.
fn is_seen(draw: &&BoxDraw) -> bool {
    let [.., width, height] = draw.rect;
    let border = draw
        .border
        .is_some_and(|b| b.width > 0.0 && b.color[3] > 0.0);
    width > 0.0 && height > 0.0 && (draw.color[3] > 0.0 || border)
}

#[cfg(test)]
mod tests;
