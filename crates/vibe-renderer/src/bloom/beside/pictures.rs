//! The textures of the small picture, and the passes that begin to draw it.

use wgpu::{Color, Device, LoadOp, StoreOp, TextureView};

use super::smooth::Kept;
use super::{small_size, texture, Canvas};
use crate::bloom::beside_pipelines::SAMPLES;
use crate::pass::NodeContext;
use crate::timing::TimedEncoder;

/// The textures of the small picture.
#[derive(Clone)]
pub(super) struct Pictures {
    /// The light of a frame.
    pub view: TextureView,
    pub samples: TextureView,
    /// Where it was in the frame before, and how much of it counts.
    pub places: TextureView,
    pub place_samples: TextureView,
    /// The light over time.
    pub kept: Kept,
    /// The nearest of the bodies that hide.
    pub depth: TextureView,
    /// The nearest of the bodies that are drawn wider than they are, where they are. They hide
    /// each other and the larger ones, and are not in `depth`, so that none hides itself.
    pub small_depth: TextureView,
}

impl Pictures {
    pub fn new(device: &Device, canvas: Canvas) -> Self {
        let small = small_size(canvas);
        let light = wgpu::TextureFormat::Rgba16Float;
        let depth = wgpu::TextureFormat::Depth32Float;
        Self {
            view: texture(device, small, light, 1),
            samples: texture(device, small, light, SAMPLES),
            places: texture(device, small, light, 1),
            place_samples: texture(device, small, light, SAMPLES),
            kept: Kept::new(device, small),
            depth: texture(device, small, depth, SAMPLES),
            small_depth: texture(device, small, depth, SAMPLES),
        }
    }
}

/// Begins the pass for the light, with nothing in the small picture. It only reads the depth.
pub(super) fn start_light<'a>(
    ctx: &'a mut NodeContext<'_>,
    pictures: &Pictures,
    has_over: bool,
) -> wgpu::RenderPass<'a> {
    // What is seen through adds to them.
    let places = if has_over {
        StoreOp::Store
    } else {
        StoreOp::Discard
    };
    let target = |view, resolved, store| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: Some(resolved),
            ops: wgpu::Operations {
                load: LoadOp::Clear(Color::TRANSPARENT),
                store,
            },
            depth_slice: None,
        })
    };
    ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Glow Beside Pass"),
        color_attachments: &[
            target(&pictures.samples, &pictures.view, StoreOp::Discard),
            target(&pictures.place_samples, &pictures.places, places),
        ],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &pictures.depth,
            depth_ops: None,
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// Begins a pass for the depth of what hides.
pub(super) fn start_hiding<'a>(
    ctx: &'a mut NodeContext<'_>,
    depth: &TextureView,
    load: LoadOp<f32>,
) -> wgpu::RenderPass<'a> {
    ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Glow Beside Depth Pass"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load,
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
