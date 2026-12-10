//! The two passes that compute a texture from the depth: motion vectors and the pyramid of
//! depth. They are made when some feature reads them.

use std::sync::{Arc, Mutex};

use super::frame::{FrameBuilder, Slot};
use super::FrameTargets;
use crate::depth_prepass::HizPyramidPipeline;
use crate::feature::RenderFeature;
use crate::graph::{ComputePassBuilder, ComputePassExecutionContext, TextureHandle};
use crate::pass::{MotionVectorsPass, Node, NodeContext, PassResources};

/// What is computed from the depth of solid objects when a later feature reads it.
pub(super) struct FromDepth;

impl RenderFeature for FromDepth {
    fn name(&self) -> &'static str {
        "made from depth"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        motion_vectors(frame, targets);
        hiz(frame, targets);
    }
}

/// How far each pixel moved since the frame before. Temporal anti-aliasing reads it.
fn motion_vectors(frame: &mut FrameBuilder, targets: &FrameTargets) {
    let Some(motion) = targets.motion_vectors else {
        return;
    };
    let depth = targets.depth;
    let (width, height) = (frame.plan.width, frame.plan.height);
    let shared = Arc::clone(&frame.shared);
    let node: Slot<MotionVectorsPass> = Arc::new(Mutex::new(None));
    let pass = ComputePassBuilder::new("motion_vectors")
        .read(depth)
        .write(motion)
        .build();
    frame.graph.add_compute_pass(pass, move |ctx| {
        let mut resources = shared.lock().expect("graph frame resources lock poisoned");
        let mut guard = node.lock().expect("motion vectors node lock poisoned");
        let node = guard
            .get_or_insert_with(|| MotionVectorsPass::new(ctx.device, ctx.queue, width, height));
        run_motion_vectors(ctx, node, &mut resources, depth, motion);
    });
}

fn run_motion_vectors(
    ctx: &mut ComputePassExecutionContext<'_>,
    node: &MotionVectorsPass,
    resources: &mut PassResources,
    depth: TextureHandle,
    motion: TextureHandle,
) {
    let Some(depth_resource) = ctx.get_texture_resource(depth) else {
        log::warn!("Motion vectors pass missing depth texture");
        return;
    };
    resources.targets.depth = Some(Arc::clone(&depth_resource.view));
    resources.targets.motion_vectors = ctx
        .get_texture_resource(motion)
        .map(|resource| Arc::clone(&resource.view));

    let mut node_ctx = NodeContext {
        device: ctx.device,
        queue: ctx.queue,
        encoder: ctx.encoder,
        frame_index: resources.frame_index,
        delta_time: resources.delta_time,
        surface_format: resources.surface_format,
    };

    if let Err(err) = node.run(&mut node_ctx, resources) {
        log::warn!("Motion vectors pass failed: {}", err);
    }
}

/// The pyramid of depth, for the passes that march a ray over the picture.
fn hiz(frame: &mut FrameBuilder, targets: &FrameTargets) {
    let Some(hiz) = targets.hiz_pyramid else {
        return;
    };
    let depth = targets.depth;
    let size = (frame.plan.width, frame.plan.height);
    let pipeline: Slot<HizPyramidPipeline> = Arc::new(Mutex::new(None));
    let pass = ComputePassBuilder::new("hiz_generate")
        .read(depth)
        .write(hiz)
        .build();
    frame.graph.add_compute_pass(pass, move |ctx| {
        let mut guard = pipeline.lock().expect("graph hiz pipeline lock poisoned");
        let pipeline = guard.get_or_insert_with(|| HizPyramidPipeline::new(ctx.device));
        run_hiz(ctx, pipeline, depth, hiz, size);
    });
}

fn run_hiz(
    ctx: &mut ComputePassExecutionContext<'_>,
    pipeline: &HizPyramidPipeline,
    depth: TextureHandle,
    hiz: TextureHandle,
    (width, height): (u32, u32),
) {
    let Some(depth_resource) = ctx.get_texture_resource(depth) else {
        log::warn!("Render graph pass 'hiz_generate' missing depth view");
        return;
    };
    let depth_view = Arc::clone(&depth_resource.view);
    let Some(hiz_resource) = ctx.get_texture_resource(hiz) else {
        log::warn!("Render graph pass 'hiz_generate' missing hiz resource");
        return;
    };
    let Some(hiz_texture) = hiz_resource.texture.as_ref().map(Arc::clone) else {
        log::warn!("Render graph pass 'hiz_generate' missing hiz texture handle");
        return;
    };

    pipeline.generate_from_texture(
        ctx.encoder,
        ctx.device,
        ctx.queue,
        depth_view.as_ref(),
        hiz_texture.as_ref(),
        width,
        height,
    );
}
