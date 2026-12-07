//! The passes that draw the scene: shadows, depth, the sky, and the surfaces.

use std::sync::Arc;

use super::frame::Frame;
use crate::graph::{DepthAttachmentDesc, RenderPassBuilder};
use crate::pass::{
    DepthPrepass, GBufferPass, IndirectLightPass, LocalShadowPass, OpaquePass, ShadowPass,
    SkyboxPass, SsaoPass, SsrPass, TransparentPass, HDR_FORMAT,
};

/// The shadows of the sun.
pub(super) fn shadows(frame: &mut Frame<'_>) {
    let Some(order) = frame.order.shadow else {
        return;
    };
    let cascades = frame.config.shadows.cascades;
    let pass = RenderPassBuilder::new("shadows").write_buffer(order);
    frame.add(pass, move |ctx| {
        ShadowPass::new(ctx.device, ctx.queue, cascades)
    });
}

/// The shadows of lamps.
pub(super) fn local_shadows(frame: &mut Frame<'_>) {
    if !frame.config.features.shadows {
        return;
    }
    let order = frame.link("order_local_shadows");
    let resolution = frame.config.shadows.lamp_resolution;
    let pass = RenderPassBuilder::new("local_shadows").write_buffer(order);
    frame.add(pass, move |ctx| {
        LocalShadowPass::new(ctx.device, ctx.queue, resolution)
    });
    frame.order.local_shadows = Some(order);
}

pub(super) fn indirect_light(frame: &mut Frame<'_>) {
    if !frame.config.features.indirect_light {
        return;
    }
    let order = frame.link("order_indirect_light");
    let node = Arc::clone(&frame.world.kept.indirect_light);
    let pass = RenderPassBuilder::new("indirect_light").write_buffer(order);
    frame.add_kept(pass, node, move |ctx| IndirectLightPass::new(ctx.device));
    frame.order.indirect_light = Some(order);
}

/// Depth before colour. With normals and roughness when a later pass reads them.
pub(super) fn depth(frame: &mut Frame<'_>) {
    let plan = frame.plan;
    let depth = frame.handles.depth;
    let name = if plan.needs_gbuffer {
        "gbuffer"
    } else {
        "depth_prepass"
    };
    let mut pass = RenderPassBuilder::new(name)
        .set_depth_attachment_desc(DepthAttachmentDesc::clear(depth))
        .write(depth);
    for target in [frame.handles.normals, frame.handles.roughness]
        .into_iter()
        .flatten()
    {
        pass = pass.write(target);
    }
    pass = pass.write_buffer(frame.order.skybox);
    if let Some(order) = frame.order.shadow {
        pass = pass.read_buffer(order);
    }

    let (width, height, hiz) = (plan.width, plan.height, plan.hiz_enabled);
    let format = plan.depth_format;
    if plan.needs_gbuffer {
        let deferred = plan.deferred;
        frame.add(pass, move |ctx| {
            GBufferPass::new(ctx.device, ctx.queue, width, height, hiz, format, deferred)
        });
    } else {
        frame.add(pass, move |ctx| {
            DepthPrepass::new(ctx.device, width, height, hiz, format)
        });
    }
}

/// Ambient occlusion dims indirect light, so it runs before the surfaces are lit.
pub(super) fn ssao(frame: &mut Frame<'_>) {
    let Some(order) = frame.order.ssao else {
        return;
    };
    let settings = frame.config.ssao.clone();
    let (width, height) = (frame.plan.width, frame.plan.height);
    let mut pass = RenderPassBuilder::new("ssao")
        .read(frame.handles.depth)
        .read_buffer(frame.order.skybox)
        .write_buffer(order);
    if let Some(normals) = frame.handles.normals {
        pass = pass.read(normals);
    }
    frame.add(pass, move |ctx| {
        SsaoPass::new(ctx.device, width, height, &settings)
    });
}

pub(super) fn skybox(frame: &mut Frame<'_>) {
    let hdr = frame.handles.hdr;
    let depth_format = frame.plan.depth_format;
    let pass = RenderPassBuilder::new("skybox")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::read_only(frame.handles.depth))
        .write(hdr)
        .read_buffer(frame.order.skybox)
        .write_buffer(frame.order.opaque);
    frame.add(pass, move |ctx| {
        SkyboxPass::new(ctx.device, HDR_FORMAT, depth_format)
    });
}

/// The surfaces that hide what is behind them.
pub(super) fn opaque(frame: &mut Frame<'_>) {
    let (hdr, depth) = (frame.handles.hdr, frame.handles.depth);
    let order = &frame.order;
    let mut pass = RenderPassBuilder::new("opaque")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::load(depth))
        .write_many([hdr, depth])
        .read_buffer(order.opaque)
        .write_buffer(order.transparent);
    let before = [order.ssao, order.local_shadows, order.indirect_light];
    for order in before.into_iter().flatten() {
        pass = pass.read_buffer(order);
    }
    let (depth_format, deferred) = (frame.plan.depth_format, frame.plan.deferred);
    frame.add(pass, move |ctx| {
        OpaquePass::new(ctx.device, ctx.queue, HDR_FORMAT, depth_format, deferred)
    });
    frame.order.last = frame.order.transparent;
}

/// Reflections from the picture itself. They only know the solid surfaces.
pub(super) fn ssr(frame: &mut Frame<'_>) {
    let Some(order) = frame.order.ssr else {
        return;
    };
    let settings = frame.config.ssr_settings();
    let (width, height) = (frame.plan.width, frame.plan.height);
    let mut pass = RenderPassBuilder::new("ssr")
        .read(frame.handles.hdr)
        .read(frame.handles.depth)
        .read_buffer(frame.order.last)
        .write_buffer(order);
    if let Some(hiz) = frame.handles.hiz_pyramid {
        pass = pass.read(hiz);
    }
    frame.add(pass, move |ctx| {
        SsrPass::new(ctx.device, width, height, &settings)
    });
    frame.order.last = order;
}

/// The surfaces that show what is behind them. After the reflections.
pub(super) fn transparent(frame: &mut Frame<'_>) {
    let (hdr, depth) = (frame.handles.hdr, frame.handles.depth);
    let depth_format = frame.plan.depth_format;
    let pass = RenderPassBuilder::new("transparent")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::read_only(depth))
        .read(depth)
        .write(hdr)
        .read_buffer(frame.order.last)
        .write_buffer(frame.order.post);
    frame.add(pass, move |ctx| {
        TransparentPass::new(ctx.device, ctx.queue, HDR_FORMAT, depth_format)
    });
    frame.order.last = frame.order.post;
}
