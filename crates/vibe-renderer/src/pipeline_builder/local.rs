//! Local exposure: the base brightness of the picture, which the tone mapping reads.

use super::frame::{FrameBuilder, KeptPass, Version};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::RenderPassBuilder;
use crate::pass::LocalExposurePass;

/// Bright regions of the picture get an exposure of their own (ADR-0125). This pass finds
/// them; the tone mapping, which has the settings, applies it.
#[derive(Default)]
pub(super) struct LocalContrast {
    passes: KeptPass<LocalExposurePass>,
}

impl Version for LocalContrast {
    type Settings = ();

    fn new((): ()) -> Self {
        Self::default()
    }

    fn configure(&mut self, (): ()) {}
}

impl RenderFeature for LocalContrast {
    fn name(&self) -> &'static str {
        "local exposure"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let grid = frame.declare_texture("local exposure");
        let pass = RenderPassBuilder::new("local exposure")
            .read(targets.display_hdr)
            .write(grid);
        let node = self.passes.node(frame.plan(), &());
        frame.add_display(pass, targets, node, |ctx| {
            LocalExposurePass::new(ctx.device)
        });
        targets.local_exposure = Some(grid);
    }
}
