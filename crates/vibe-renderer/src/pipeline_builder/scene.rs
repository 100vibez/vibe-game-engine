//! The features that draw the scene: shadows, indirect light, the surface of solid objects,
//! ambient occlusion, reflections and transparent objects.

use super::frame::{FrameBuilder, KeptNode, KeptPass, Version};
use super::FrameTargets;
use crate::csm::CsmConfig;
use crate::feature::{Reads, RenderFeature};
use crate::graph::{DepthAttachmentDesc, RenderPassBuilder, TextureHandle};
use crate::pass::{
    DepthPrepass, GBufferPass, LocalShadowPass, OpaquePass, ReflectionProbePass, ShadowPass,
    SkyboxPass, SsaoPass, SsrPass, TransparentPass, HDR_FORMAT,
};
use crate::pbr::SurfaceShader;
use crate::slots::ProbeDetail;
use crate::ssao::SsaoSettings;
use crate::ssr::{Mirror, SsrSettings};

/// The shadows of the sun, in cascades.
pub(super) struct Cascades {
    settings: CsmConfig,
    passes: KeptPass<ShadowPass, CsmConfig>,
}

version!(Cascades, CsmConfig);

impl RenderFeature for Cascades {
    fn name(&self) -> &'static str {
        "shadows of the sun"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let maps = frame.declare_texture("shadow_maps");
        let cascades = frame.declare_buffer("cascades");
        let count = self.settings;
        let pass = RenderPassBuilder::new("shadows")
            .write(maps)
            .write_buffer(cascades);
        let node = self.passes.node(frame.plan(), &self.settings);
        frame.add_kept(pass, targets, node, move |gpu| {
            ShadowPass::new(gpu.device, gpu.queue, count)
        });
        targets.shadow_maps = Some(maps);
        targets.cascades = Some(cascades);
    }
}

/// The shadows of point and spot lights, in maps that they share.
pub(super) struct SharedLampMaps {
    settings: u32,
    passes: KeptPass<LocalShadowPass, u32>,
}

version!(SharedLampMaps, u32);

impl RenderFeature for SharedLampMaps {
    fn name(&self) -> &'static str {
        "shadows of lamps"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let maps = frame.declare_texture("lamp_shadow_maps");
        let lamps = frame.declare_buffer("lamp_shadows");
        let resolution = self.settings;
        let pass = RenderPassBuilder::new("local_shadows")
            .write(maps)
            .write_buffer(lamps);
        let node = self.passes.node(frame.plan(), &self.settings);
        frame.add_kept(pass, targets, node, move |gpu| {
            LocalShadowPass::new(gpu.device, gpu.queue, resolution)
        });
        targets.lamp_shadow_maps = Some(maps);
        targets.lamp_shadows = Some(lamps);
    }
}

/// Reflection probes: boxes whose surroundings are drawn from their middle when the scene or
/// the light changes (ADR-0095). Chosen from the frame in which a scene first has one.
pub(super) struct ReflectionProbes {
    /// The shader of the surfaces of the frame, which the probes are drawn with.
    /// How fine they can be.
    settings: (SurfaceShader, ProbeDetail),
    passes: KeptPass<ReflectionProbePass, (SurfaceShader, ProbeDetail)>,
}

version!(ReflectionProbes, (SurfaceShader, ProbeDetail));

impl RenderFeature for ReflectionProbes {
    fn name(&self) -> &'static str {
        "reflection probes"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let probes = frame.declare_texture("reflection_probes");
        let t = &*targets;
        let read = [t.shadow_maps, t.lamp_shadow_maps, t.probes, t.open_sky];
        let pass = RenderPassBuilder::new("reflection_probes")
            .read_many(read.into_iter().flatten())
            .write(probes);
        let pass = read_light_buffers(pass, t);
        let (shader, detail) = self.settings;
        let node = self.passes.node(frame.plan(), &self.settings);
        frame.add_kept(pass, targets, node, move |gpu| {
            ReflectionProbePass::new(gpu.device, gpu.queue, shader, detail)
        });
        targets.reflection_probes = Some(probes);
    }
}

/// The first half of the surface of solid objects: their depth, with normals and roughness
/// when a later feature reads them, and with base colour and emission when the surfaces are
/// lit afterwards.
pub(super) struct SurfaceDepth {
    settings: SurfaceParts,
    passes: (KeptPass<GBufferPass, SurfaceParts>, KeptPass<DepthPrepass>),
}

/// What the first half of the surface draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SurfaceParts {
    /// The surfaces are lit afterwards.
    pub deferred: bool,
    /// Surfaces have clear coats.
    pub coats: bool,
}

version!(SurfaceDepth, SurfaceParts);

impl RenderFeature for SurfaceDepth {
    fn name(&self) -> &'static str {
        "surface"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let plan = frame.plan();
        let depth = targets.depth;
        let gbuffer = targets.normals.is_some();
        let name = if gbuffer { "gbuffer" } else { "depth_prepass" };
        if self.settings.deferred {
            targets.base_color = Some(frame.declare_texture("base_color"));
            targets.emissive = Some(frame.declare_texture("emissive"));
        }
        let t = &*targets;
        let made = [t.normals, t.roughness, t.base_color, t.emissive];
        let pass = RenderPassBuilder::new(name)
            .set_depth_attachment_desc(DepthAttachmentDesc::clear(depth))
            .write(depth)
            .write_many(made.into_iter().flatten());

        let (width, height, format) = (plan.width, plan.height, plan.depth_format);
        if gbuffer {
            let SurfaceParts { deferred, coats } = self.settings;
            let node = self.passes.0.node(plan, &self.settings);
            frame.add_kept(pass, targets, node, move |gpu| {
                GBufferPass::new(
                    gpu.device, gpu.queue, width, height, format, deferred, coats,
                )
            });
        } else {
            let node = self.passes.1.node(plan, &());
            frame.add_kept(pass, targets, node, move |gpu| {
                DepthPrepass::new(gpu.device, width, height, format)
            });
        }
    }
}

/// Ambient occlusion on the screen. It dims indirect light, so it runs before the surfaces
/// are lit.
pub(super) struct ScreenSpaceOcclusion {
    settings: SsaoSettings,
    passes: KeptPass<SsaoPass, SsaoSettings>,
}

version!(ScreenSpaceOcclusion, SsaoSettings);

impl RenderFeature for ScreenSpaceOcclusion {
    fn name(&self) -> &'static str {
        "ambient occlusion"
    }

    fn reads(&self) -> Reads {
        Reads {
            normals: true,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let Some(normals) = frame.need("ssao", "normals", targets.normals) else {
            return;
        };
        let occlusion = frame.declare_texture("occlusion");
        let settings = self.settings.clone();
        let (width, height) = (frame.plan().width, frame.plan().height);
        let pass = RenderPassBuilder::new("ssao")
            .read_many([targets.depth, normals])
            .write(occlusion);
        let node = self.passes.node(frame.plan(), &self.settings);
        let init = move |gpu: super::making::PassGpu<'_>| {
            SsaoPass::new(gpu.device, width, height, &settings)
        };
        frame.add_pass(
            pass,
            targets,
            node,
            init,
            move |ssao, ctx, resources| match ssao.draw(ctx, resources)? {
                Some(view) => resources.give(occlusion, view),
                None => Ok(()),
            },
        );
        targets.occlusion = Some(occlusion);
    }
}

/// Short shadows on the screen where objects touch. They add no pass: the surface reads the
/// pyramid of depth and switches the effect on in its shader.
pub(super) struct ScreenSpaceContactShadows;

impl Version for ScreenSpaceContactShadows {
    type Settings = ();

    fn new((): ()) -> Self {
        Self
    }

    fn configure(&mut self, (): ()) {}
}

impl RenderFeature for ScreenSpaceContactShadows {
    fn name(&self) -> &'static str {
        "contact shadows"
    }

    fn reads(&self) -> Reads {
        Reads {
            depth_pyramid: true,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, _frame: &mut FrameBuilder, _targets: &mut FrameTargets) {}
}

/// The second half of the surface of solid objects: the sky behind them, and their light.
pub(super) struct SurfaceLight {
    settings: SurfaceSettings,
    passes: (
        KeptPass<SkyboxPass, bool>,
        KeptPass<OpaquePass, SurfaceSettings>,
    ),
}

/// What the light of the surface is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SurfaceSettings {
    /// The surfaces were drawn into the G-buffer, and are lit now.
    pub deferred: bool,
    /// The versions of the slots that its shader contains.
    pub shader: SurfaceShader,
}

version!(SurfaceLight, SurfaceSettings);

impl RenderFeature for SurfaceLight {
    fn name(&self) -> &'static str {
        "surface"
    }

    fn reads(&self) -> Reads {
        Reads {
            normals: self.settings.deferred,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let sky = self.passes.0.node(frame.plan(), &targets.lit_air.is_some());
        skybox(frame, targets, sky);
        let settings = self.settings;
        let deferred = settings.deferred;
        if deferred && !gbuffer_made(frame, targets) {
            return;
        }
        let t = &*targets;
        let (hdr, depth) = (t.hdr, t.depth);
        let gbuffer = [t.normals, t.roughness, t.base_color, t.emissive];
        let gbuffer = gbuffer.map(|texture| texture.filter(|_| deferred));
        let read = lights(t).into_iter().chain([
            t.occlusion,
            t.hiz_pyramid,
            t.volume_light,
            t.ray_shadows,
        ]);
        let pass = RenderPassBuilder::new("opaque")
            .add_color_attachment(hdr, None)
            .set_depth_attachment_desc(DepthAttachmentDesc::load(depth))
            .write_many([hdr, depth])
            .read_many(read.chain(gbuffer).flatten());
        let pass = read_light_buffers(pass, t);
        let depth_format = frame.plan().depth_format;
        let node = self.passes.1.node(frame.plan(), &settings);
        frame.add_kept(pass, targets, node, move |gpu| {
            let shader = settings.shader;
            OpaquePass::new(
                gpu.device,
                gpu.queue,
                HDR_FORMAT,
                depth_format,
                deferred,
                shader,
            )
        });
    }
}

fn skybox(frame: &mut FrameBuilder, targets: &FrameTargets, node: KeptNode<SkyboxPass>) {
    let (hdr, depth) = (targets.hdr, targets.depth);
    let depth_format = frame.plan().depth_format;
    let lit_air = targets.lit_air.is_some();
    let pass = RenderPassBuilder::new("skybox")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::read_only(depth))
        .read(depth)
        .read_many(targets.lit_air)
        .write(hdr);
    frame.add_kept(pass, targets, node, move |gpu| {
        SkyboxPass::new(gpu.device, HDR_FORMAT, depth_format, lit_air)
    });
}

/// Whether the G-buffer holds all that deferred lighting reads. Each part is needed.
fn gbuffer_made(frame: &mut FrameBuilder, t: &FrameTargets) -> bool {
    let inputs = [
        ("normals", t.normals),
        ("roughness", t.roughness),
        ("base colour", t.base_color),
        ("emission", t.emissive),
    ];
    inputs
        .into_iter()
        .all(|(input, made)| frame.need("opaque", input, made).is_some())
}

/// The textures of the sun, the lamps, the probes, the openness of the sky and the air, which surfaces read to be lit.
pub(super) fn lights(t: &FrameTargets) -> [Option<TextureHandle>; 7] {
    [
        t.shadow_maps,
        t.lamp_shadow_maps,
        t.probes,
        t.open_sky,
        t.reflection_probes,
        t.air,
        t.lit_air,
    ]
}

/// The buffers that say how the shadow maps are read.
pub(super) fn read_light_buffers(
    mut pass: RenderPassBuilder,
    t: &FrameTargets,
) -> RenderPassBuilder {
    for buffer in [t.cascades, t.lamp_shadows].into_iter().flatten() {
        pass = pass.read_buffer(buffer);
    }
    pass
}

/// ScreenSpaceReflections from the picture itself. They only know the solid surfaces.
pub(super) struct ScreenSpaceReflections {
    settings: (SsrSettings, Mirror),
    passes: KeptPass<SsrPass, (SsrSettings, Mirror)>,
}

version!(ScreenSpaceReflections, (SsrSettings, Mirror));

impl RenderFeature for ScreenSpaceReflections {
    fn name(&self) -> &'static str {
        "reflections"
    }

    fn reads(&self) -> Reads {
        Reads {
            normals: true,
            depth_pyramid: true,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let t = &*targets;
        let inputs = [
            frame.need("ssr", "normals", t.normals),
            frame.need("ssr", "roughness", t.roughness),
            frame.need("ssr", "the pyramid of depth", t.hiz_pyramid),
        ];
        let [Some(normals), Some(roughness), Some(hiz)] = inputs else {
            return;
        };
        let (settings, mirror) = self.settings;
        let (width, height) = (frame.plan().width, frame.plan().height);
        let pass = RenderPassBuilder::new("ssr")
            .read_many([t.hdr, t.depth, normals, roughness, hiz])
            .read_many(t.reflection_probes)
            .read_many(t.base_color.filter(|_| mirror.reads_coat()))
            .write(t.hdr);
        let node = self.passes.node(frame.plan(), &self.settings);
        frame.add_kept(pass, targets, node, move |gpu| {
            SsrPass::new(gpu.device, width, height, &settings, mirror)
        });
    }
}

/// The surfaces that show what is behind them, sorted and blended. After the reflections.
#[derive(Default)]
pub(super) struct SortedBlended {
    /// The versions of the slots that its shader contains.
    settings: SurfaceShader,
    passes: KeptPass<TransparentPass, SurfaceShader>,
}

version!(SortedBlended, SurfaceShader);

impl RenderFeature for SortedBlended {
    fn name(&self) -> &'static str {
        "transparent objects"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let t = &*targets;
        let (hdr, depth) = (t.hdr, t.depth);
        let read = lights(t).into_iter().chain([t.hiz_pyramid]).flatten();
        let pass = RenderPassBuilder::new("transparent")
            .add_color_attachment(hdr, None)
            .set_depth_attachment_desc(DepthAttachmentDesc::read_only(depth))
            .read(depth)
            .read_many(read)
            .write(hdr);
        let pass = read_light_buffers(pass, t);
        let depth_format = frame.plan().depth_format;
        let shader = self.settings;
        let node = self.passes.node(frame.plan(), &shader);
        frame.add_kept(pass, targets, node, move |gpu| {
            TransparentPass::new(gpu.device, gpu.queue, HDR_FORMAT, depth_format, shader)
        });
    }
}
