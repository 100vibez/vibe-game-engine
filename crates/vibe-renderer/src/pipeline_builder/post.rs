//! The passes that work on the finished picture of the scene.

use std::sync::{Arc, Mutex};

use super::frame::Frame;
use crate::graph::{RenderPassBuilder, TextureDesc};
use crate::pass::{
    AAPass, BloomPass, ExposurePass, ScalePass, ScaleSource, TemporalPass, TonemapPass,
};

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

/// From the render size to the size of the display, after temporal anti-aliasing. Not in the
/// frame when both sizes are the same.
pub(super) fn scale(frame: &mut Frame<'_>) {
    if !frame.scales() {
        return;
    }
    let order = frame.link("order_scale");
    let pass = RenderPassBuilder::new("scale")
        .read(frame.handles.hdr)
        .read_buffer(frame.order.last)
        .add_color_attachment(frame.handles.display_hdr, None)
        .write(frame.handles.display_hdr)
        .write_buffer(order);
    frame.add_into_display(pass, |ctx| ScalePass::new(ctx.device, ScaleSource::Frame));
    frame.order.last = order;
}

/// The exposure follows the brightness of the picture.
pub(super) fn exposure(frame: &mut Frame<'_>) {
    if !frame.config.features.auto_exposure {
        return;
    }
    let order = frame.link("order_exposure");
    let hdr = frame.handles.display_hdr;
    let settings = frame.config.output.auto_exposure;
    let node = Arc::clone(&frame.world.kept.exposure);
    let pass = RenderPassBuilder::new("exposure")
        .read(hdr)
        .read_buffer(frame.order.last)
        .write(hdr)
        .write_buffer(order);
    frame.add_display(pass, node, move |ctx| {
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
    let (width, height) = (frame.plan.display_width, frame.plan.display_height);
    let pass = RenderPassBuilder::new("bloom")
        .read(frame.handles.display_hdr)
        .read_buffer(frame.order.last)
        .write_buffer(frame.order.bloom)
        .write(tag);
    frame.add_display(pass, Arc::new(Mutex::new(None)), move |ctx| {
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
        .read(frame.handles.display_hdr)
        .write(target)
        .read_buffer(frame.order.last);
    if let Some(tag) = frame.order.bloom_tag {
        pass = pass.read(tag);
    }
    frame.add_display(pass, Arc::new(Mutex::new(None)), move |ctx| {
        TonemapPass::with_size(
            ctx.device,
            ctx.queue,
            plan.surface_format,
            plan.display_width,
            plan.display_height,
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
            plan.display_width,
            plan.display_height,
            plan.surface_format,
            plan.aa_mode,
            settings,
        )
    });
}
