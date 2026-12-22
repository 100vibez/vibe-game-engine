//! The sized-lamp visibility pass, after G-buffer and motion vectors and before lighting.
use super::frame::{FrameBuilder, KeptPass, Version};
use super::FrameTargets;
use crate::feature::{Reads, RenderFeature};
use crate::graph::{ComputePassBuilder, ComputePassExecutionContext};
use crate::rays::shadows::RayLampShadowPass;
use crate::rays::RayShadowDenoiser;

pub(super) struct RayLampShadows {
    settings: RayShadowDenoiser,
    passes: KeptPass<RayLampShadowPass, RayShadowDenoiser>,
}

version!(RayLampShadows, RayShadowDenoiser);

impl RenderFeature for RayLampShadows {
    fn name(&self) -> &'static str {
        "sized lamp shadows"
    }

    fn reads(&self) -> Reads {
        Reads {
            normals: true,
            motion: true,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let Some(normals) = frame.need("ray_lamp_shadows", "normals", targets.normals) else {
            return;
        };
        let Some(motion) = frame.need("ray_lamp_shadows", "motion", targets.motion_vectors) else {
            return;
        };
        let visibility = frame.declare_texture("ray_lamp_visibility");
        let pass = ComputePassBuilder::new("ray_lamp_shadows")
            .read(targets.depth)
            .read(normals)
            .read(motion)
            .write(visibility);
        let node = self.passes.node(frame.plan(), &self.settings);
        let denoiser = self.settings;
        let init = |ctx: &ComputePassExecutionContext<'_>| RayLampShadowPass::new(ctx.device);
        frame.add_compute(pass, targets, node, init, move |pass, ctx, resources| {
            let visibility = pass.draw(ctx, resources, denoiser)?;
            resources.outputs.borrow_mut().ray_shadows = Some(visibility);
            Ok(())
        });
        targets.ray_shadows = Some(visibility);
    }
}
