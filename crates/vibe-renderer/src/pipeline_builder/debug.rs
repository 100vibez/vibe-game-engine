//! The views that show one part of the frame in place of the picture.
//!
//! Only the view that the configuration chooses is in the frame (`debug.mode`).

use super::frame::{FrameBuilder, KeptNode, KeptPass, Version};
use super::FrameTargets;
use crate::feature::{Reads, RenderFeature};
use crate::graph::RenderPassBuilder;
use crate::pass::material_debug::MaterialDebug;
use crate::pass::{
    DepthDebugPass, HizDebugPass, OverdrawDebugPass, ScalePass, ShadowDebugPass, HDR_FORMAT,
};
use crate::pipeline_config::DebugVisualization;

const BLACK: Option<[f32; 4]> = Some([0.0, 0.0, 0.0, 1.0]);

/// The view that shows one part of the frame.
pub(super) struct DebugViews {
    settings: DebugVisualization,
    passes: Passes,
}

#[derive(Default)]
struct Passes {
    material: KeptPass<MaterialDebug, bool>,
    depth: KeptPass<DepthDebugPass>,
    hiz: KeptPass<HizDebugPass>,
    shadow: KeptPass<ShadowDebugPass>,
    overdraw: KeptPass<OverdrawDebugPass>,
    scale: KeptPass<ScalePass>,
}

version!(DebugViews, DebugVisualization);

impl RenderFeature for DebugViews {
    fn name(&self) -> &'static str {
        "debug views"
    }

    fn reads(&self) -> Reads {
        Reads {
            depth_pyramid: self.settings == DebugVisualization::HiZ,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let (plan, passes) = (frame.plan(), &mut self.passes);
        match self.settings {
            DebugVisualization::Unlit | DebugVisualization::Wireframe => {
                let wire = self.settings == DebugVisualization::Wireframe;
                let name = if wire {
                    "wireframe_debug"
                } else {
                    "unlit_debug"
                };
                let pass = RenderPassBuilder::new(name)
                    .add_color_attachment(targets.hdr, BLACK)
                    .read(targets.hdr)
                    .read(targets.depth)
                    .write(targets.hdr);
                let node = passes.material.node(plan, &wire);
                frame.add_kept(pass, targets, node, move |gpu| {
                    MaterialDebug::new(
                        gpu.device,
                        gpu.queue,
                        plan.depth_format,
                        (plan.width, plan.height),
                        wire,
                    )
                });
                // Sprites and text follow this pass, then the ordinary scale.
                return;
            }
            DebugVisualization::Depth => depth_debug(frame, targets, passes.depth.node(plan, &())),
            DebugVisualization::HiZ => hiz_debug(frame, targets, passes.hiz.node(plan, &())),
            DebugVisualization::ShadowCascades | DebugVisualization::ShadowAtlas => {
                shadow_debug(frame, targets, passes.shadow.node(plan, &()));
            }
            DebugVisualization::Overdraw => {
                overdraw_debug(frame, targets, passes.overdraw.node(plan, &()));
            }
        }
        if targets.scales() {
            scale(frame, targets, passes.scale.node(plan, &()));
        }
    }
}

fn depth_debug(frame: &mut FrameBuilder, targets: &FrameTargets, node: KeptNode<DepthDebugPass>) {
    let pass = RenderPassBuilder::new("depth_debug")
        .add_color_attachment(targets.hdr, BLACK)
        .read(targets.depth);
    frame.add_kept(pass, targets, node, |gpu| {
        DepthDebugPass::new(gpu.device, HDR_FORMAT)
    });
}

fn hiz_debug(frame: &mut FrameBuilder, targets: &FrameTargets, node: KeptNode<HizDebugPass>) {
    let hdr = targets.hdr;
    let mut pass = RenderPassBuilder::new("hiz_debug")
        .add_color_attachment(hdr, BLACK)
        .read(hdr);
    if let Some(hiz) = targets.hiz_pyramid {
        pass = pass.read(hiz);
    }
    frame.add_kept(pass, targets, node, |gpu| {
        HizDebugPass::new(gpu.device, HDR_FORMAT)
    });
}

fn shadow_debug(frame: &mut FrameBuilder, targets: &FrameTargets, node: KeptNode<ShadowDebugPass>) {
    let hdr = targets.hdr;
    let mut pass = RenderPassBuilder::new("shadow_debug")
        .add_color_attachment(hdr, BLACK)
        .read(hdr)
        .read(targets.depth);
    if let (Some(maps), Some(cascades)) = (targets.shadow_maps, targets.cascades) {
        pass = pass.read(maps).read_buffer(cascades);
    }
    frame.add_kept(pass, targets, node, |gpu| {
        ShadowDebugPass::new(gpu.device, HDR_FORMAT)
    });
}

fn overdraw_debug(
    frame: &mut FrameBuilder,
    targets: &FrameTargets,
    node: KeptNode<OverdrawDebugPass>,
) {
    let hdr = targets.hdr;
    let depth_format = frame.plan().depth_format;
    let pass = RenderPassBuilder::new("overdraw_debug")
        .add_color_attachment(hdr, BLACK)
        .read(hdr)
        .read(targets.depth);
    frame.add_kept(pass, targets, node, move |gpu| {
        OverdrawDebugPass::new(gpu.device, HDR_FORMAT, depth_format)
    });
}

/// The debug views are drawn at the render size, with its depth. While one is shown, it
/// replaces the picture at the size of the display.
fn scale(frame: &mut FrameBuilder, targets: &FrameTargets, node: KeptNode<ScalePass>) {
    let pass = RenderPassBuilder::new("debug_scale")
        .read(targets.hdr)
        .add_color_attachment(targets.display_hdr, None)
        .write(targets.display_hdr);
    let framed = super::post::framed(&frame.plan());
    frame.add_into_display(pass, targets, node, move |gpu| {
        ScalePass::new(gpu.device, framed)
    });
}
