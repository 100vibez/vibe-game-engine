//! The passes that work on the finished picture of the scene.

use std::sync::{Arc, Mutex};

use super::frame::Frame;
use crate::graph::RenderPassBuilder;
use crate::pass::{
    AAPass, BloomPass, ExposurePass, ScalePass, ScaleSource, TemporalPass, TonemapPass,
};

/// Temporal anti-aliasing: the picture is mixed with the pictures before it.
pub(super) fn taa(frame: &mut Frame<'_>) {
    if !frame.config.features.taa {
        return;
    }
    let motion = frame.handles.motion_vectors;
    let Some(motion) = frame.need("taa", "motion vectors", motion) else {
        return;
    };
    let hdr = frame.handles.hdr;
    let (width, height) = (frame.plan.width, frame.plan.height);
    let pass = RenderPassBuilder::new("taa")
        .read_many([hdr, frame.handles.depth, motion])
        .write(hdr);
    frame.add(pass, move |ctx| {
        TemporalPass::new(ctx.device, width, height)
    });
}

/// From the render size to the size of the display, after temporal anti-aliasing. Not in the
/// frame when both sizes are the same.
pub(super) fn scale(frame: &mut Frame<'_>) {
    if !frame.scales() {
        return;
    }
    let pass = RenderPassBuilder::new("scale")
        .read(frame.handles.hdr)
        .add_color_attachment(frame.handles.display_hdr, None)
        .write(frame.handles.display_hdr);
    frame.add_into_display(pass, |ctx| ScalePass::new(ctx.device, ScaleSource::Frame));
}

/// The exposure follows the brightness of the picture.
pub(super) fn exposure(frame: &mut Frame<'_>) {
    if !frame.config.features.auto_exposure {
        return;
    }
    let exposure = frame.graph.declare_pass_buffer("exposure");
    let settings = frame.config.output.auto_exposure;
    let node = Arc::clone(&frame.world.kept.exposure);
    let pass = RenderPassBuilder::new("exposure")
        .read(frame.handles.display_hdr)
        .write_buffer(exposure);
    frame.add_display(pass, node, move |ctx| {
        ExposurePass::new(ctx.device, settings)
    });
    frame.handles.exposure = Some(exposure);
}

pub(super) fn bloom(frame: &mut Frame<'_>) {
    if !frame.config.features.bloom {
        return;
    }
    let bloom = frame.graph.declare_pass_texture("bloom");
    let settings = frame.config.bloom.clone();
    let (width, height) = (frame.plan.display_width, frame.plan.display_height);
    let pass = RenderPassBuilder::new("bloom")
        .read(frame.handles.display_hdr)
        .write(bloom);
    let pass = read_exposure(pass, frame);
    frame.add_display(pass, Arc::new(Mutex::new(None)), move |ctx| {
        BloomPass::new(ctx.device, width, height, &settings)
    });
    frame.handles.bloom = Some(bloom);
}

/// The exposure, for the passes that read it when there is one.
fn read_exposure(pass: RenderPassBuilder, frame: &Frame<'_>) -> RenderPassBuilder {
    match frame.handles.exposure {
        Some(exposure) => pass.read_buffer(exposure),
        None => pass,
    }
}

/// From the range of light of the scene to the range of the screen.
pub(super) fn tonemap(frame: &mut Frame<'_>) {
    let target = frame.handles.ldr_output.unwrap_or(frame.handles.output);
    let plan = frame.plan;
    let read = [Some(frame.handles.display_hdr), frame.handles.bloom];
    let pass = RenderPassBuilder::new("tonemap")
        .add_color_attachment(target, None)
        .read_many(read.into_iter().flatten())
        .write(target);
    let pass = read_exposure(pass, frame);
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
    if !frame.config.features.fxaa {
        return;
    }
    let ldr = frame.handles.ldr_output;
    let Some(ldr) = frame.need("aa", "the tone mapped picture", ldr) else {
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
