//! The air between the camera and the surfaces: a volume that the shaders of surfaces read
//! (ADR-0072).

use super::frame::{FrameBuilder, KeptPass, Version};
use super::FrameTargets;
use crate::air_volume::AirVolumeSettings;
use crate::feature::RenderFeature;
use crate::graph::ComputePassBuilder;
use crate::pass::{AirVolumePass, Node};

/// The volume of the air, filled before the surfaces are lit.
pub(super) struct AirVolume {
    settings: AirVolumeSettings,
    passes: KeptPass<AirVolumePass, AirVolumeSettings>,
}

version!(AirVolume, AirVolumeSettings);

impl RenderFeature for AirVolume {
    fn name(&self) -> &'static str {
        "air"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let volume = frame.declare_texture("air");
        let settings = self.settings;
        let pass = ComputePassBuilder::new("air_volume").write(volume);
        let node = self.passes.node(frame.plan(), &self.settings);
        frame.add_compute(
            pass,
            targets,
            node,
            move |ctx| AirVolumePass::new(ctx.device, settings),
            |pass, ctx, resources| pass.run(ctx, resources),
        );
        targets.air = Some(volume);
    }
}
