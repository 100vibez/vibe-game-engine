//! The two passes that compute a texture from the depth: motion vectors and the pyramid of
//! depth. They are made when some feature reads them.

use super::frame::{FrameBuilder, KeptNode, KeptPass, Version};
use super::FrameTargets;
use crate::depth_prepass::HizPyramidPipeline;
use crate::feature::RenderFeature;
use crate::graph::{ComputePassBuilder, ComputePassExecutionContext};
use crate::pass::{MotionVectorsPass, Node};

/// What is computed from the depth of solid objects when a later feature reads it.
#[derive(Default)]
pub(super) struct FromDepth {
    passes: (KeptPass<MotionVectorsPass>, KeptPass<HizPyramidPipeline>),
}

impl Version for FromDepth {
    type Settings = ();

    fn new((): ()) -> Self {
        Self::default()
    }

    fn configure(&mut self, (): ()) {}
}

impl RenderFeature for FromDepth {
    fn name(&self) -> &'static str {
        "made from depth"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let plan = frame.plan();
        motion_vectors(frame, targets, self.passes.0.node(plan, &()));
        hiz(frame, targets, self.passes.1.node(plan, &()));
    }
}

/// How far each pixel moved since the frame before. Temporal anti-aliasing reads it.
fn motion_vectors(
    frame: &mut FrameBuilder,
    targets: &FrameTargets,
    node: KeptNode<MotionVectorsPass>,
) {
    let Some(motion) = targets.motion_vectors else {
        return;
    };
    let (width, height) = (frame.plan().width, frame.plan().height);
    let pass = ComputePassBuilder::new("motion_vectors")
        .read(targets.depth)
        .write(motion);
    let init = move |ctx: &ComputePassExecutionContext<'_>| {
        MotionVectorsPass::new(ctx.device, ctx.queue, width, height)
    };
    frame.add_compute(pass, targets, node, init, |pass, ctx, resources| {
        pass.run(ctx, resources)
    });
}

/// The pyramid of depth, for the passes that march a ray over the picture.
fn hiz(frame: &mut FrameBuilder, targets: &FrameTargets, node: KeptNode<HizPyramidPipeline>) {
    let Some(hiz) = targets.hiz_pyramid else {
        return;
    };
    let depth = targets.depth;
    let (width, height) = (frame.plan().width, frame.plan().height);
    let pass = ComputePassBuilder::new("hiz_generate")
        .read(depth)
        .write(hiz);
    let init = |ctx: &ComputePassExecutionContext<'_>| HizPyramidPipeline::new(ctx.device);
    frame.add_compute(
        pass,
        targets,
        node,
        init,
        move |pipeline, ctx, resources| {
            let depth = resources.texture(depth)?;
            let pyramid = resources.texture_object(hiz)?;
            pipeline.generate_from_texture(
                ctx.encoder,
                ctx.device,
                ctx.queue,
                ctx.bind_groups,
                &depth,
                &pyramid,
                width,
                height,
            );
            Ok(())
        },
    );
}
