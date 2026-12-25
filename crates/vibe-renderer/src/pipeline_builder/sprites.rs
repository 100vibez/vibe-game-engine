//! The feature that draws the sprites.

use super::frame::{FrameBuilder, KeptPass};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::{DepthAttachmentDesc, RenderPassBuilder};
use crate::pass::{SpritePass, SpriteSettings};

/// The sprites, over solid and transparent objects and behind the texts in the world. With a
/// lens they come after it, and each has the blur of its own distance (REQ-RND-100). It is in
/// the frame from the first sprite on
/// ([`FrameFeatures::draw_sprites`](super::FrameFeatures::draw_sprites)).
#[derive(Default)]
pub(super) struct SpritesInWorld(KeptPass<SpritePass, SpriteSettings>);

impl RenderFeature for SpritesInWorld {
    fn name(&self) -> &'static str {
        "sprites"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let settings = SpriteSettings {
            lit_air: targets.lit_air.is_some(),
            draws_motion: targets.motion_vectors.is_some(),
            lens: targets.after_lens,
            depth_format: frame.plan().depth_format,
        };
        let written = [Some(targets.hdr), targets.motion_vectors];
        let pass = RenderPassBuilder::new("sprites")
            .add_color_attachment(targets.hdr, None)
            .set_depth_attachment_desc(DepthAttachmentDesc::read_only(targets.depth))
            .read(targets.depth)
            .read_many(targets.lit_air)
            .write_many(written.into_iter().flatten());
        let node = self.0.node(frame.plan(), &settings);
        frame.add_kept(pass, targets, node, move |gpu| {
            SpritePass::new(gpu.device, settings)
        });
    }
}
