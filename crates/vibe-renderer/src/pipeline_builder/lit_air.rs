//! The light in the air: of lamps, and of the sun with its shadows (ADR-0174).

use super::frame::{FrameBuilder, KeptPass, Version};
use super::FrameTargets;
use crate::feature::RenderFeature;
use crate::graph::ComputePassBuilder;
use crate::pass::{LitAirPass, LitAirReads};

/// The light in the air, filled after the shadow maps, the probes and the depth of the surfaces, and before
/// everything that is seen through it.
pub(super) struct LitAir {
    settings: LitAirReads,
    passes: KeptPass<LitAirPass, LitAirReads>,
}

version!(LitAir, LitAirReads);

impl RenderFeature for LitAir {
    fn name(&self) -> &'static str {
        "lit air"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let volume = frame.declare_texture("lit_air");
        let depth = self.settings.depth.then_some(targets.depth);
        let mut pass = ComputePassBuilder::new("lit_air").write(volume);
        for texture in [
            targets.air,
            targets.shadow_maps,
            targets.lamp_shadow_maps,
            targets.probes,
            depth,
        ]
        .into_iter()
        .flatten()
        {
            pass = pass.read(texture);
        }
        for buffer in [targets.cascades, targets.lamp_shadows]
            .into_iter()
            .flatten()
        {
            pass = pass.read_buffer(buffer);
        }
        let reads = self.settings;
        let node = self.passes.node(frame.plan(), &reads);
        frame.add_compute(
            pass,
            targets,
            node,
            move |gpu| LitAirPass::new(gpu.device, reads),
            move |pass, ctx, resources| {
                let depth = depth.map(|depth| resources.texture(depth)).transpose()?;
                pass.fill(ctx, resources, depth.as_deref())
            },
        );
        targets.lit_air = Some(volume);
    }
}

#[cfg(test)]
mod tests {
    use crate::pipeline_builder::{build_forward_plus_pipeline, FrameFeatures, RenderWorldData};
    use crate::{LitAir, RenderConfig};

    #[test]
    fn the_air_is_filled_after_the_depth_and_before_its_readers() {
        let config = RenderConfig {
            lit_air: LitAir::Volume,
            ..RenderConfig::default()
        };
        let world = RenderWorldData {
            target_size: (1280, 720),
            ..Default::default()
        };

        let pipeline = build_forward_plus_pipeline(&config, &world, &mut FrameFeatures::default())
            .expect("pipeline builds");
        let order: Vec<_> = pipeline.graph.execution_order().map(|p| p.name()).collect();

        let place = |name| order.iter().position(|pass| *pass == name).expect(name);
        let depth = order
            .iter()
            .position(|pass| ["gbuffer", "depth_prepass"].contains(pass));
        assert!(depth.expect("a depth") < place("lit_air"), "{order:?}");
        assert!(place("lit_air") < place("skybox"), "{order:?}");
        assert!(place("lit_air") < place("opaque"), "{order:?}");
    }
}
