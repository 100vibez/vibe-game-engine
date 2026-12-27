//! The feature of the light that bounces, from probes in a grid.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::frame::{FrameBuilder, KeptNode, Version};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::RenderPassBuilder;
use crate::pass::IndirectLightPass;

/// Indirect light from probes in a grid. The probes keep the light they gathered when the
/// frame is put together again.
#[derive(Default)]
pub(super) struct Probes {
    node: KeptNode<IndirectLightPass>,
    /// The hold of the scenes of the rays, for tests (ADR-0140).
    hold: Arc<AtomicBool>,
    /// Whether nobody sees the picture, so that the probes measure more in a frame.
    unseen: Arc<AtomicBool>,
}

impl Version for Probes {
    type Settings = ();

    fn new((): ()) -> Self {
        Self::default()
    }

    fn configure(&mut self, (): ()) {}
}

impl Probes {
    #[cfg(test)]
    pub fn node(&self) -> KeptNode<IndirectLightPass> {
        Arc::clone(&self.node)
    }

    /// Whether the probes still measure. Before their first frame they do not.
    pub fn measure(&self) -> bool {
        self.rests().is_some_and(|rests| !rests)
    }

    /// Whether the probes rest, or `None` before their first frame.
    pub fn rests(&self) -> Option<bool> {
        let pass = self.node.lock().expect("probes lock poisoned");
        pass.as_ref().map(IndirectLightPass::rests)
    }

    /// How often each probe measured the scene, or `None` without probes.
    pub fn rounds(&self) -> Option<u32> {
        let pass = self.node.lock().expect("probes lock poisoned");
        pass.as_ref().and_then(IndirectLightPass::rounds)
    }

    /// Whether the scene has probes at the surfaces around the camera.
    pub fn at_surfaces(&self) -> bool {
        let pass = self.node.lock().expect("probes lock poisoned");
        pass.as_ref().is_some_and(IndirectLightPass::has_surfaces)
    }

    /// Says whether nobody sees the picture (`FrameFeatures::draw_unseen`).
    pub fn draw_unseen(&self, on: bool) {
        self.unseen.store(on, Ordering::Relaxed);
    }

    /// Holds back the scenes of the rays that have been prepared, or lets them in again.
    pub fn hold(&self, on: bool) {
        self.hold.store(on, Ordering::Relaxed);
    }
}

impl RenderFeature for Probes {
    fn name(&self) -> &'static str {
        "indirect light"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let probes = frame.declare_texture("probes");
        let pass = RenderPassBuilder::new("indirect_light").write(probes);
        let node = Arc::clone(&self.node);
        let (hold, unseen) = (Arc::clone(&self.hold), Arc::clone(&self.unseen));
        frame.add_kept(pass, targets, node, move |gpu| {
            IndirectLightPass::with_switches(gpu.device, Arc::clone(&hold), Arc::clone(&unseen))
        });
        targets.probes = Some(probes);
    }
}
