//! The passes that draw the scene: shadows, depth, the sky, and the surfaces.

use std::sync::Arc;

use super::frame::Frame;
use super::FrameTargets;
use crate::graph::{DepthAttachmentDesc, RenderPassBuilder, TextureHandle};
use crate::pass::{
    DepthPrepass, GBufferPass, IndirectLightPass, LocalShadowPass, OpaquePass, ShadowPass,
    SkyboxPass, SsaoPass, SsrPass, TransparentPass, HDR_FORMAT,
};

/// The shadows of the sun.
pub(super) fn shadows(frame: &mut Frame<'_>) {
    if !frame.config.features.shadows {
        return;
    }
    let maps = frame.graph.declare_pass_texture("shadow_maps");
    let cascades = frame.graph.declare_pass_buffer("cascades");
    let count = frame.config.shadows.cascades;
    let pass = RenderPassBuilder::new("shadows")
        .write(maps)
        .write_buffer(cascades);
    frame.add(pass, move |ctx| {
        ShadowPass::new(ctx.device, ctx.queue, count)
    });
    frame.handles.shadow_maps = Some(maps);
    frame.handles.cascades = Some(cascades);
}

/// The shadows of lamps.
pub(super) fn local_shadows(frame: &mut Frame<'_>) {
    if !frame.config.features.shadows {
        return;
    }
    let maps = frame.graph.declare_pass_texture("lamp_shadow_maps");
    let lamps = frame.graph.declare_pass_buffer("lamp_shadows");
    let resolution = frame.config.shadows.lamp_resolution;
    let pass = RenderPassBuilder::new("local_shadows")
        .write(maps)
        .write_buffer(lamps);
    frame.add(pass, move |ctx| {
        LocalShadowPass::new(ctx.device, ctx.queue, resolution)
    });
    frame.handles.lamp_shadow_maps = Some(maps);
    frame.handles.lamp_shadows = Some(lamps);
}

pub(super) fn indirect_light(frame: &mut Frame<'_>) {
    if !frame.config.features.indirect_light {
        return;
    }
    let probes = frame.graph.declare_pass_texture("probes");
    let node = Arc::clone(&frame.world.kept.indirect_light);
    let pass = RenderPassBuilder::new("indirect_light").write(probes);
    frame.add_kept(pass, node, move |ctx| IndirectLightPass::new(ctx.device));
    frame.handles.probes = Some(probes);
}

/// Depth before colour. With normals and roughness when a later pass reads them, and with
/// base colour and emission when the surfaces are lit afterwards.
pub(super) fn depth(frame: &mut Frame<'_>) {
    let plan = frame.plan;
    let depth = frame.handles.depth;
    let name = if plan.needs_gbuffer {
        "gbuffer"
    } else {
        "depth_prepass"
    };
    if plan.deferred {
        frame.handles.base_color = Some(frame.graph.declare_pass_texture("base_color"));
        frame.handles.emissive = Some(frame.graph.declare_pass_texture("emissive"));
    }
    let h = &frame.handles;
    let made = [h.normals, h.roughness, h.base_color, h.emissive];
    let pass = RenderPassBuilder::new(name)
        .set_depth_attachment_desc(DepthAttachmentDesc::clear(depth))
        .write(depth)
        .write_many(made.into_iter().flatten());

    let (width, height) = (plan.width, plan.height);
    let format = plan.depth_format;
    if plan.needs_gbuffer {
        let deferred = plan.deferred;
        frame.add(pass, move |ctx| {
            GBufferPass::new(ctx.device, ctx.queue, width, height, format, deferred)
        });
    } else {
        frame.add(pass, move |ctx| {
            DepthPrepass::new(ctx.device, width, height, format)
        });
    }
}

/// Ambient occlusion dims indirect light, so it runs before the surfaces are lit.
pub(super) fn ssao(frame: &mut Frame<'_>) {
    if !frame.config.features.ssao {
        return;
    }
    let Some(normals) = frame.need("ssao", "normals", frame.handles.normals) else {
        return;
    };
    let occlusion = frame.graph.declare_pass_texture("occlusion");
    let settings = frame.config.ssao.clone();
    let (width, height) = (frame.plan.width, frame.plan.height);
    let pass = RenderPassBuilder::new("ssao")
        .read_many([frame.handles.depth, normals])
        .write(occlusion);
    frame.add(pass, move |ctx| {
        SsaoPass::new(ctx.device, width, height, &settings)
    });
    frame.handles.occlusion = Some(occlusion);
}

pub(super) fn skybox(frame: &mut Frame<'_>) {
    let (hdr, depth) = (frame.handles.hdr, frame.handles.depth);
    let depth_format = frame.plan.depth_format;
    let pass = RenderPassBuilder::new("skybox")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::read_only(depth))
        .read(depth)
        .write(hdr);
    frame.add(pass, move |ctx| {
        SkyboxPass::new(ctx.device, HDR_FORMAT, depth_format)
    });
}

/// The surfaces that hide what is behind them.
pub(super) fn opaque(frame: &mut Frame<'_>) {
    let deferred = frame.plan.deferred;
    if deferred && !gbuffer_made(frame) {
        return;
    }
    let (hdr, depth) = (frame.handles.hdr, frame.handles.depth);
    let h = &frame.handles;
    let gbuffer =
        [h.normals, h.roughness, h.base_color, h.emissive].map(|t| t.filter(|_| deferred));
    let read = lights(h).into_iter().chain([h.occlusion, h.hiz_pyramid]);
    let pass = RenderPassBuilder::new("opaque")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::load(depth))
        .write_many([hdr, depth])
        .read_many(read.chain(gbuffer).flatten());
    let pass = read_light_buffers(pass, h);
    let depth_format = frame.plan.depth_format;
    frame.add(pass, move |ctx| {
        OpaquePass::new(ctx.device, ctx.queue, HDR_FORMAT, depth_format, deferred)
    });
}

/// Whether the G-buffer holds all that deferred lighting reads. Each part is needed.
fn gbuffer_made(frame: &mut Frame<'_>) -> bool {
    let h = frame.handles.clone();
    let inputs = [
        ("normals", h.normals),
        ("roughness", h.roughness),
        ("base colour", h.base_color),
        ("emission", h.emissive),
    ];
    inputs
        .into_iter()
        .all(|(input, made)| frame.need("opaque", input, made).is_some())
}

/// The textures of the sun, the lamps and the probes, which surfaces read to be lit.
fn lights(h: &FrameTargets) -> [Option<TextureHandle>; 3] {
    [h.shadow_maps, h.lamp_shadow_maps, h.probes]
}

/// The buffers that say how the shadow maps are read.
fn read_light_buffers(mut pass: RenderPassBuilder, h: &FrameTargets) -> RenderPassBuilder {
    for buffer in [h.cascades, h.lamp_shadows].into_iter().flatten() {
        pass = pass.read_buffer(buffer);
    }
    pass
}

/// Reflections from the picture itself. They only know the solid surfaces.
pub(super) fn ssr(frame: &mut Frame<'_>) {
    if !frame.config.features.ssr {
        return;
    }
    let h = frame.handles.clone();
    let inputs = [
        frame.need("ssr", "normals", h.normals),
        frame.need("ssr", "roughness", h.roughness),
        frame.need("ssr", "the pyramid of depth", h.hiz_pyramid),
    ];
    let [Some(normals), Some(roughness), Some(hiz)] = inputs else {
        return;
    };
    let settings = frame.config.ssr_settings();
    let (width, height) = (frame.plan.width, frame.plan.height);
    let pass = RenderPassBuilder::new("ssr")
        .read_many([h.hdr, h.depth, normals, roughness, hiz])
        .write(h.hdr);
    frame.add(pass, move |ctx| {
        SsrPass::new(ctx.device, width, height, &settings)
    });
}

/// The surfaces that show what is behind them. After the reflections.
pub(super) fn transparent(frame: &mut Frame<'_>) {
    let (hdr, depth) = (frame.handles.hdr, frame.handles.depth);
    let h = &frame.handles;
    let read = lights(h).into_iter().chain([h.hiz_pyramid]).flatten();
    let pass = RenderPassBuilder::new("transparent")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::read_only(depth))
        .read(depth)
        .read_many(read)
        .write(hdr);
    let pass = read_light_buffers(pass, h);
    let depth_format = frame.plan.depth_format;
    frame.add(pass, move |ctx| {
        TransparentPass::new(ctx.device, ctx.queue, HDR_FORMAT, depth_format)
    });
}
