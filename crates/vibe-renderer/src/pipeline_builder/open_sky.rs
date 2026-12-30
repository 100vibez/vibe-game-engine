//! The feature of the part of the sky that each place sees.

use std::sync::Arc;

use super::frame::{FrameBuilder, KeptNode, Version};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::RenderPassBuilder;
use crate::pass::OpenSkyPass;
use crate::QualityTier;

/// The volume around the camera. It is kept when the frame is put together again.
pub(super) struct OpenSky {
    node: KeptNode<OpenSkyPass>,
    tier: QualityTier,
}

impl Version for OpenSky {
    type Settings = QualityTier;

    fn new(tier: QualityTier) -> Self {
        Self {
            node: Arc::default(),
            tier,
        }
    }

    fn configure(&mut self, tier: QualityTier) {
        if tier != self.tier {
            *self = Self::new(tier);
        }
    }
}

impl OpenSky {
    /// Whether the volume is there for the scene as it is, or `None` before the first frame.
    pub fn rests(&self) -> Option<bool> {
        let pass = self.node.lock().expect("open sky lock poisoned");
        pass.as_ref().map(OpenSkyPass::rests)
    }

    /// Makes so many blocks in each frame, and none on the threads. Before the first frame it does
    /// nothing.
    pub fn pace(&self, blocks: Option<f32>) {
        if let Some(pass) = &*self.node.lock().expect("open sky lock poisoned") {
            pass.pace(blocks);
        }
    }
}

impl RenderFeature for OpenSky {
    fn name(&self) -> &'static str {
        "openness of the sky"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let cells = frame.declare_texture("open_sky");
        let pass = RenderPassBuilder::new("open_sky").write(cells);
        let (node, tier) = (Arc::clone(&self.node), self.tier);
        frame.add_kept(pass, targets, node, move |gpu| {
            OpenSkyPass::new(gpu.device, tier)
        });
        targets.open_sky = Some(cells);
    }
}
