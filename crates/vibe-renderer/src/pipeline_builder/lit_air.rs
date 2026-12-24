//! The light in the air: of lamps, and of the sun with its shadows (ADR-0174).

use super::frame::{FrameBuilder, KeptPass, Version};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::ComputePassBuilder;
use crate::pass::{LitAirPass, LitAirShadows};

/// The light in the air, filled after the shadow maps and before everything that is seen
/// through it.
pub(super) struct LitAir {
    settings: LitAirShadows,
    passes: KeptPass<LitAirPass, LitAirShadows>,
}

version!(LitAir, LitAirShadows);

impl RenderFeature for LitAir {
    fn name(&self) -> &'static str {
        "lit air"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let volume = frame.declare_texture("lit_air");
        let mut pass = ComputePassBuilder::new("lit_air").write(volume);
        for texture in [targets.air, targets.shadow_maps, targets.lamp_shadow_maps] {
            if let Some(texture) = texture {
                pass = pass.read(texture);
            }
        }
        for buffer in [targets.cascades, targets.lamp_shadows]
            .into_iter()
            .flatten()
        {
            pass = pass.read_buffer(buffer);
        }
        let shadows = self.settings;
        let node = self.passes.node(frame.plan(), &shadows);
        frame.add_compute(
            pass,
            targets,
            node,
            move |gpu| LitAirPass::new(gpu.device, shadows),
            |pass, ctx, resources| pass.fill(ctx, resources),
        );
        targets.lit_air = Some(volume);
    }
}
