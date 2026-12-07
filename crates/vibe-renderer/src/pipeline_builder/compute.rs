//! The two passes that compute a texture from the depth: motion vectors and the pyramid of
//! depth.

use std::sync::{Arc, Mutex};

use super::frame::Frame;
use crate::depth_prepass::HizPyramidPipeline;
use crate::graph::{ComputePassBuilder, ComputePassExecutionContext, TextureHandle};
use crate::kept_passes::Slot;
use crate::pass::{resources, MotionVectorsPass, Node, NodeContext, PassResources};

/// How far each pixel moved since the frame before. Temporal anti-aliasing reads it.
pub(super) fn motion_vectors(frame: &mut Frame<'_>) {
    let Some(motion) = frame.handles.motion_vectors else {
        return;
    };
    let depth = frame.handles.depth;
    let (width, height) = (frame.plan.width, frame.plan.height);
    let shared = Arc::clone(&frame.shared);
    let node: Slot<MotionVectorsPass> = Arc::new(Mutex::new(None));
    let pass = ComputePassBuilder::new("motion_vectors")
        .read(depth)
        .write(motion)
        .build();
    frame.graph.add_compute_pass(pass, move |ctx| {
        let resources = shared.lock().expect("graph frame resources lock poisoned");
        let mut guard = node.lock().expect("motion vectors node lock poisoned");
        let node = guard
            .get_or_insert_with(|| MotionVectorsPass::new(ctx.device, ctx.queue, width, height));
        run_motion_vectors(ctx, node, &resources, depth, motion);
    });
}

fn run_motion_vectors(
    ctx: &mut ComputePassExecutionContext<'_>,
    node: &MotionVectorsPass,
    resources: &PassResources,
    depth: TextureHandle,
    motion: TextureHandle,
) {
    let Some(depth_resource) = ctx.get_texture_resource(depth) else {
        log::warn!("Motion vectors pass missing depth texture");
        return;
    };
    resources.add_texture_output(resources::DEPTH, Arc::clone(&depth_resource.view));

    if let Some(motion_resource) = ctx.get_texture_resource(motion) {
        resources.add_texture_output(resources::MOTION_VECTORS, Arc::clone(&motion_resource.view));
    }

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
pub(super) fn hiz(frame: &mut Frame<'_>) {
    let Some(hiz) = frame.handles.hiz_pyramid else {
        return;
    };
    let depth = frame.handles.depth;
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
