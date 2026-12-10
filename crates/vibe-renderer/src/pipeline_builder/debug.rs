//! The passes that show one part of the frame instead of the picture.
//!
//! They are in every frame, because a setting switches them on while the game runs.

use super::frame::Frame;
use crate::graph::RenderPassBuilder;
use crate::pass::{
    DepthDebugPass, HizDebugPass, OverdrawDebugPass, ScalePass, ScaleSource, ShadowDebugPass,
    HDR_FORMAT,
};

const BLACK: Option<[f32; 4]> = Some([0.0, 0.0, 0.0, 1.0]);

pub(super) fn depth_debug(frame: &mut Frame<'_>) {
    let pass = RenderPassBuilder::new("depth_debug")
        .add_color_attachment(frame.handles.hdr, BLACK)
        .read(frame.handles.depth);
    frame.add(pass, |ctx| DepthDebugPass::new(ctx.device, HDR_FORMAT));
}

pub(super) fn hiz_debug(frame: &mut Frame<'_>) {
    let hdr = frame.handles.hdr;
    let mut pass = RenderPassBuilder::new("hiz_debug")
        .add_color_attachment(hdr, BLACK)
        .read(hdr);
    if let Some(hiz) = frame.handles.hiz_pyramid {
        pass = pass.read(hiz);
    }
    frame.add(pass, |ctx| HizDebugPass::new(ctx.device, HDR_FORMAT));
}

pub(super) fn shadow_debug(frame: &mut Frame<'_>) {
    let hdr = frame.handles.hdr;
    let mut pass = RenderPassBuilder::new("shadow_debug")
        .add_color_attachment(hdr, BLACK)
        .read(hdr)
        .read(frame.handles.depth);
    if let (Some(maps), Some(cascades)) = (frame.handles.shadow_maps, frame.handles.cascades) {
        pass = pass.read(maps).read_buffer(cascades);
    }
    frame.add(pass, |ctx| ShadowDebugPass::new(ctx.device, HDR_FORMAT));
}

pub(super) fn overdraw_debug(frame: &mut Frame<'_>) {
    let hdr = frame.handles.hdr;
    let depth_format = frame.plan.depth_format;
    let pass = RenderPassBuilder::new("overdraw_debug")
        .add_color_attachment(hdr, BLACK)
        .read(hdr)
        .read(frame.handles.depth);
    frame.add(pass, move |ctx| {
        OverdrawDebugPass::new(ctx.device, HDR_FORMAT, depth_format)
    });
}

/// The debug views are drawn at the render size, with its depth. While one is shown, it
/// replaces the picture at the size of the display.
pub(super) fn scale(frame: &mut Frame<'_>) {
    if !frame.scales() {
        return;
    }
    let pass = RenderPassBuilder::new("debug_scale")
        .read(frame.handles.hdr)
        .add_color_attachment(frame.handles.display_hdr, None)
        .write(frame.handles.display_hdr);
    frame.add_into_display(pass, |ctx| {
        ScalePass::new(ctx.device, ScaleSource::DebugView)
    });
}
