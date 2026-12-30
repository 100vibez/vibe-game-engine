//! Half-size planar reflection, independent of screen-space reflections and the depth pyramid.

use super::frame::{FrameBuilder, KeptPass, Version};
use super::scene::{lights, read_light_buffers};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::RenderPassBuilder;
use crate::pbr::SurfaceShader;
use crate::water::WaterPass;

pub(super) struct WaterMirror {
    /// How the water is lit, and whether it marks its pixels for the reflections on the screen.
    settings: (SurfaceShader, bool),
    passes: KeptPass<WaterPass, (SurfaceShader, bool)>,
}
version!(WaterMirror, (SurfaceShader, bool));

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
        let pass = read_light_buffers(pass, targets);
        let plan = frame.plan();
        let settings = self.settings;
        let node = self.passes.node(plan, &settings);
        frame.add_kept(pass, targets, node, move |gpu| {
            WaterPass::new(
                gpu.device,
                gpu.queue,
                plan.width,
                plan.height,
                plan.depth_format,
                settings,
            )
        });
    }
}
