//! The feature that draws the texts in the world.

use super::frame::{FrameBuilder, KeptPass, Version};
use super::scene::{lights, read_light_buffers};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::{DepthAttachmentDesc, RenderPassBuilder};
use crate::pass::{WorldTextPass, WorldTextSettings};
use crate::pbr::SurfaceShader;

/// The texts in the world, over solid and transparent objects. It is in the frame from the first
/// text on ([`FrameFeatures::draw_world_text`](super::FrameFeatures::draw_world_text)).
#[derive(Default)]
pub(super) struct WorldTexts {
    /// The versions of the slots that its shader contains, and whether the lens reads how far
    /// a text is.
    settings: (SurfaceShader, bool),
    passes: KeptPass<WorldTextPass, WorldTextSettings>,
}

version!(WorldTexts, (SurfaceShader, bool));

impl RenderFeature for WorldTexts {
    fn name(&self) -> &'static str {
        "text in the world"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let t = &*targets;
        let (shader, draws_depth) = self.settings;
        let settings = WorldTextSettings {
            shader,
            draws_depth,
            draws_motion: t.motion_vectors.is_some(),
            depth_format: frame.plan().depth_format,
        };
        let depth = if draws_depth {
            DepthAttachmentDesc::load(t.depth)
        } else {
            DepthAttachmentDesc::read_only(t.depth)
        };
        let read = lights(t).into_iter().chain([t.hiz_pyramid]).flatten();
        let pass = RenderPassBuilder::new("world_text")
            .add_color_attachment(t.hdr, None)
            .set_depth_attachment_desc(depth)
            .read(t.depth)
            .read_many(read)
            .write_many([Some(t.hdr), t.motion_vectors].into_iter().flatten());
        let pass = read_light_buffers(pass, t);
        let node = self.passes.node(frame.plan(), &settings);
        frame.add_kept(pass, targets, node, move |gpu| {
            WorldTextPass::new(gpu.device, settings)
        });
    }
}
