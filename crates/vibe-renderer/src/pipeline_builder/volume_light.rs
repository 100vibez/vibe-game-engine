//! The light of the probes at each pixel, for a scene with volumes of probes (ADR-0119).

use super::frame::{FrameBuilder, KeptPass, Version};
use super::FrameTargets;
use crate::feature::{Reads, RenderFeature};
use crate::graph::RenderPassBuilder;
use crate::pass::VolumeLightPass;

/// A compute pass after the G-buffer that finds the light of the volumes and the grid for
/// each pixel, which the deferred lighting reads in place of the probes.
pub(super) struct VolumeLight {
    settings: (),
    passes: KeptPass<VolumeLightPass, ()>,
}

version!(VolumeLight, ());

impl RenderFeature for VolumeLight {
    fn name(&self) -> &'static str {
        "volume light"
    }

    fn reads(&self) -> Reads {
        Reads {
            normals: true,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let Some(normals) = frame.need("volume_light", "normals", targets.normals) else {
            return;
        };
        let light = frame.declare_texture("volume_light");
        let read = [Some(targets.depth), Some(normals), targets.probes];
        let pass = RenderPassBuilder::new("volume_light")
            .read_many(read.into_iter().flatten())
            .write(light);
        let node = self.passes.node(frame.plan(), &self.settings);
        let init =
            |ctx: &crate::graph::RenderPassExecutionContext<'_>| VolumeLightPass::new(ctx.device);
        // The light is a buffer in the outputs of the frame; the texture only orders the passes.
        frame.add_pass(pass, targets, node, init, |pass, ctx, resources| {
            let light = pass.draw(ctx, resources)?;
            resources.outputs.borrow_mut().volume_light = light;
            Ok(())
        });
        targets.volume_light = Some(light);
    }
}
