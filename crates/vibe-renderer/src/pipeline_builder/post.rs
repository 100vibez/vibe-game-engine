//! The passes that work on the finished picture of the scene.

use std::sync::Arc;

use super::frame::Frame;
use crate::graph::{RenderPassBuilder, TextureDesc};
use crate::pass::{AAPass, BloomPass, ExposurePass, TemporalPass, TonemapPass};

/// Temporal anti-aliasing: the picture is mixed with the pictures before it.
pub(super) fn taa(frame: &mut Frame<'_>) {
    let Some(motion) = frame.handles.motion_vectors else {
        return;
    };
    let order = frame.link("order_taa");
    let hdr = frame.handles.hdr;
    let (width, height) = (frame.plan.width, frame.plan.height);
    let pass = RenderPassBuilder::new("taa")
        .read(hdr)
        .read(frame.handles.depth)
        .read(motion)
        .read_buffer(frame.order.last)
        .write(hdr)
        .write_buffer(order);
    frame.add(pass, move |ctx| {
        TemporalPass::new(ctx.device, width, height)
    });
    frame.order.last = order;
}

/// The exposure follows the brightness of the picture.
pub(super) fn exposure(frame: &mut Frame<'_>) {
    if !frame.config.features.auto_exposure {
        return;
    }
    let order = frame.link("order_exposure");
    let hdr = frame.handles.hdr;
    let settings = frame.config.output.auto_exposure;
    let node = Arc::clone(&frame.world.kept.exposure);
    let pass = RenderPassBuilder::new("exposure")
        .read(hdr)
        .read_buffer(frame.order.last)
        .write(hdr)
        .write_buffer(order);
    frame.add_kept(pass, node, move |ctx| {
        ExposurePass::new(ctx.device, settings)
    });
    frame.order.last = order;
}

pub(super) fn bloom(frame: &mut Frame<'_>) {
    if !frame.config.features.bloom {
        return;
    }
    let tag = frame
        .graph
        .create_texture("bloom_dependency", TextureDesc::hdr_target(1, 1));
    let settings = frame.config.bloom.clone();
    let (width, height) = (frame.plan.width, frame.plan.height);
    let pass = RenderPassBuilder::new("bloom")
        .read(frame.handles.hdr)
        .read_buffer(frame.order.last)
        .write_buffer(frame.order.bloom)
        .write(tag);
    frame.add(pass, move |ctx| {
        BloomPass::new(ctx.device, width, height, &settings)
    });
    frame.order.last = frame.order.bloom;
    frame.order.bloom_tag = Some(tag);
}

/// From the range of light of the scene to the range of the screen.
pub(super) fn tonemap(frame: &mut Frame<'_>) {
    let target = frame.handles.ldr_output.unwrap_or(frame.handles.output);
    let plan = frame.plan;
    let mut pass = RenderPassBuilder::new("tonemap")
        .add_color_attachment(target, None)
        .read(frame.handles.hdr)
        .write(target)
        .read_buffer(frame.order.last);
    if let Some(tag) = frame.order.bloom_tag {
        pass = pass.read(tag);
    }
    frame.add(pass, move |ctx| {
        TonemapPass::with_size(
            ctx.device,
            ctx.queue,
            plan.surface_format,
            plan.width,
            plan.height,
        )
    });
}

/// Anti-aliasing reads the tone mapped picture, so it comes last.
pub(super) fn anti_aliasing(frame: &mut Frame<'_>) {
    let Some(ldr) = frame.handles.ldr_output else {
        return;
    };
    let plan = frame.plan;
    let settings = frame.config.fxaa;
    let pass = RenderPassBuilder::new("aa")
        .read(ldr)
        .write(frame.handles.output);
    frame.add(pass, move |ctx| {
        AAPass::new(
            ctx.device,
            plan.width,
            plan.height,
            plan.surface_format,
            plan.aa_mode,
            settings,
        )
    });
}
