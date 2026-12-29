//! Half-size planar reflection, independent of screen-space reflections and the depth pyramid.

use super::frame::{FrameBuilder, KeptPass, Version};
use super::scene::{lights, read_light_buffers};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::RenderPassBuilder;
use crate::water::{WaterParts, WaterPass};

pub(super) struct WaterMirror {
    settings: WaterParts,
    passes: KeptPass<WaterPass, WaterParts>,
}
version!(WaterMirror, WaterParts);

impl RenderFeature for WaterMirror {
    fn name(&self) -> &'static str {
        "level water"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let pass = RenderPassBuilder::new("level_water")
            .read_many([targets.hdr, targets.depth])
            .read_many(lights(targets).into_iter().flatten())
            .read_many(targets.lit_air)
            .read_many(
                [targets.occlusion, targets.hiz_pyramid, targets.ray_shadows]
                    .into_iter()
                    .flatten(),
            )
            .write(targets.hdr);
        let pass = pass.write_many(targets.roughness.filter(|_| self.settings.hides_rays));
        let pass = read_light_buffers(pass, targets);
        let plan = frame.plan();
        let parts = self.settings;
        let node = self.passes.node(plan, &parts);
        frame.add_kept(pass, targets, node, move |gpu| {
            WaterPass::new(
                gpu.device,
                gpu.queue,
                plan.width,
                plan.height,
                plan.depth_format,
                parts,
            )
        });
    }
}
