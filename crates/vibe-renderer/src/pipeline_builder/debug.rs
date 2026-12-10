//! The passes that show one part of the frame instead of the picture.
//!
//! They are in every frame, because a setting switches them on while the game runs.

use super::frame::FrameBuilder;
use super::FrameTargets;
use crate::feature::{Reads, RenderFeature};
use crate::graph::RenderPassBuilder;
use crate::pass::{
    DepthDebugPass, HizDebugPass, OverdrawDebugPass, ScalePass, ScaleSource, ShadowDebugPass,
    HDR_FORMAT,
};

const BLACK: Option<[f32; 4]> = Some([0.0, 0.0, 0.0, 1.0]);

/// The views that show one part of the frame.
pub(super) struct DebugViews {
    /// The view of the pyramid of depth is chosen, so the pyramid is made.
    pub depth_pyramid: bool,
}

impl RenderFeature for DebugViews {
    fn name(&self) -> &'static str {
        "debug views"
    }

    fn reads(&self) -> Reads {
        Reads {
            depth_pyramid: self.depth_pyramid,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        depth_debug(frame, targets);
        hiz_debug(frame, targets);
        shadow_debug(frame, targets);
        overdraw_debug(frame, targets);
        if targets.scales() {
            scale(frame, targets);
        }
    }
}

fn depth_debug(frame: &mut FrameBuilder, targets: &FrameTargets) {
    let pass = RenderPassBuilder::new("depth_debug")
        .add_color_attachment(targets.hdr, BLACK)
        .read(targets.depth);
    frame.add(pass, targets, |ctx| {
        DepthDebugPass::new(ctx.device, HDR_FORMAT)
    });
}

fn hiz_debug(frame: &mut FrameBuilder, targets: &FrameTargets) {
    let hdr = targets.hdr;
    let mut pass = RenderPassBuilder::new("hiz_debug")
        .add_color_attachment(hdr, BLACK)
        .read(hdr);
    if let Some(hiz) = targets.hiz_pyramid {
        pass = pass.read(hiz);
    }
    frame.add(pass, targets, |ctx| {
        HizDebugPass::new(ctx.device, HDR_FORMAT)
    });
}

fn shadow_debug(frame: &mut FrameBuilder, targets: &FrameTargets) {
    let hdr = targets.hdr;
    let mut pass = RenderPassBuilder::new("shadow_debug")
        .add_color_attachment(hdr, BLACK)
        .read(hdr)
        .read(targets.depth);
    if let (Some(maps), Some(cascades)) = (targets.shadow_maps, targets.cascades) {
        pass = pass.read(maps).read_buffer(cascades);
    }
    frame.add(pass, targets, |ctx| {
        ShadowDebugPass::new(ctx.device, HDR_FORMAT)
    });
}

fn overdraw_debug(frame: &mut FrameBuilder, targets: &FrameTargets) {
    let hdr = targets.hdr;
    let depth_format = frame.plan.depth_format;
    let pass = RenderPassBuilder::new("overdraw_debug")
        .add_color_attachment(hdr, BLACK)
        .read(hdr)
        .read(targets.depth);
    frame.add(pass, targets, move |ctx| {
        OverdrawDebugPass::new(ctx.device, HDR_FORMAT, depth_format)
    });
}

/// The debug views are drawn at the render size, with its depth. While one is shown, it
/// replaces the picture at the size of the display.
fn scale(frame: &mut FrameBuilder, targets: &FrameTargets) {
    let pass = RenderPassBuilder::new("debug_scale")
        .read(targets.hdr)
        .add_color_attachment(targets.display_hdr, None)
        .write(targets.display_hdr);
    frame.add_into_display(pass, targets, |ctx| {
        ScalePass::new(ctx.device, ScaleSource::DebugView)
    });
}
