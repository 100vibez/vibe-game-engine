//! The features that draw the scene: shadows, indirect light, the surface of solid objects,
//! ambient occlusion, reflections and transparent objects.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::frame::{FrameBuilder, KeptNode, KeptPass, Version};
use super::FrameTargets;
use crate::csm::CsmConfig;
use crate::feature::{Reads, RenderFeature};
use crate::graph::{
    DepthAttachmentDesc, RenderPassBuilder, RenderPassExecutionContext, TextureHandle,
};
use crate::pass::{
    DepthPrepass, GBufferPass, IndirectLightPass, LocalShadowPass, OpaquePass, ReflectionProbePass,
    ShadowPass, SkyboxPass, SsaoPass, SsrPass, TransparentPass, HDR_FORMAT,
};
use crate::pbr::SurfaceShader;
use crate::ssao::SsaoSettings;
use crate::ssr::SsrSettings;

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
        frame.add_kept(pass, targets, node, move |ctx| {
            ShadowPass::new(ctx.device, ctx.queue, count)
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
        frame.add_kept(pass, targets, node, move |ctx| {
            LocalShadowPass::new(ctx.device, ctx.queue, resolution)
        });
        targets.lamp_shadow_maps = Some(maps);
        targets.lamp_shadows = Some(lamps);
    }
}

/// Indirect light from probes in a grid. The probes keep the light they gathered when the
/// frame is put together again.
#[derive(Default)]
pub(super) struct Probes {
    node: KeptNode<IndirectLightPass>,
    /// The hold of the scenes of the rays, for tests (ADR-0140).
    hold: Arc<AtomicBool>,
    /// Whether nobody sees the picture, so that the probes measure more in a frame.
    unseen: Arc<AtomicBool>,
}

impl Version for Probes {
    type Settings = ();

    fn new((): ()) -> Self {
        Self::default()
    }

    fn configure(&mut self, (): ()) {}
}

impl Probes {
    #[cfg(test)]
    pub fn node(&self) -> KeptNode<IndirectLightPass> {
        Arc::clone(&self.node)
    }

    /// Whether the probes still measure. Before their first frame they do not.
    pub fn measure(&self) -> bool {
        self.rests().is_some_and(|rests| !rests)
    }

    /// Whether the probes rest, or `None` before their first frame.
    pub fn rests(&self) -> Option<bool> {
        let pass = self.node.lock().expect("probes lock poisoned");
        pass.as_ref().map(IndirectLightPass::rests)
    }

    /// How often each probe measured the scene, or `None` without probes.
    pub fn rounds(&self) -> Option<u32> {
        let pass = self.node.lock().expect("probes lock poisoned");
        pass.as_ref().and_then(IndirectLightPass::rounds)
    }

    /// Says whether nobody sees the picture (`FrameFeatures::draw_unseen`).
    pub fn draw_unseen(&self, on: bool) {
        self.unseen.store(on, Ordering::Relaxed);
    }

    /// Holds back the scenes of the rays that have been prepared, or lets them in again.
    pub fn hold(&self, on: bool) {
        self.hold.store(on, Ordering::Relaxed);
    }
}

impl RenderFeature for Probes {
    fn name(&self) -> &'static str {
        "indirect light"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let probes = frame.declare_texture("probes");
        let pass = RenderPassBuilder::new("indirect_light").write(probes);
        let node = Arc::clone(&self.node);
        let (hold, unseen) = (Arc::clone(&self.hold), Arc::clone(&self.unseen));
        frame.add_kept(pass, targets, node, move |ctx| {
            IndirectLightPass::with_switches(ctx.device, Arc::clone(&hold), Arc::clone(&unseen))
        });
        targets.probes = Some(probes);
    }
}

/// Reflection probes: boxes whose surroundings are drawn from their middle when the scene or
/// the light changes (ADR-0095). Chosen from the frame in which a scene first has one.
pub(super) struct ReflectionProbes {
    /// The shader of the surfaces of the frame, which the probes are drawn with.
    settings: SurfaceShader,
    passes: KeptPass<ReflectionProbePass, SurfaceShader>,
}

version!(ReflectionProbes, SurfaceShader);

impl RenderFeature for ReflectionProbes {
    fn name(&self) -> &'static str {
        "reflection probes"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let probes = frame.declare_texture("reflection_probes");
        let t = &*targets;
        let read = [t.shadow_maps, t.lamp_shadow_maps, t.probes];
        let pass = RenderPassBuilder::new("reflection_probes")
            .read_many(read.into_iter().flatten())
            .write(probes);
        let pass = read_light_buffers(pass, t);
        let shader = self.settings;
        let node = self.passes.node(frame.plan(), &shader);
        frame.add_kept(pass, targets, node, move |ctx| {
            ReflectionProbePass::new(ctx.device, ctx.queue, shader)
        });
        targets.reflection_probes = Some(probes);
    }
}

/// The first half of the surface of solid objects: their depth, with normals and roughness
/// when a later feature reads them, and with base colour and emission when the surfaces are
/// lit afterwards.
pub(super) struct SurfaceDepth {
    /// The surfaces are lit afterwards.
    settings: bool,
    passes: (KeptPass<GBufferPass, bool>, KeptPass<DepthPrepass>),
}

version!(SurfaceDepth, bool);

impl RenderFeature for SurfaceDepth {
    fn name(&self) -> &'static str {
        "surface"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let plan = frame.plan();
        let depth = targets.depth;
        let gbuffer = targets.normals.is_some();
        let name = if gbuffer { "gbuffer" } else { "depth_prepass" };
        if self.settings {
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
            let deferred = self.settings;
            let node = self.passes.0.node(plan, &deferred);
            frame.add_kept(pass, targets, node, move |ctx| {
                GBufferPass::new(ctx.device, ctx.queue, width, height, format, deferred)
            });
        } else {
            let node = self.passes.1.node(plan, &());
            frame.add_kept(pass, targets, node, move |ctx| {
                DepthPrepass::new(ctx.device, width, height, format)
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
        let init = move |ctx: &RenderPassExecutionContext<'_>| {
            SsaoPass::new(ctx.device, width, height, &settings)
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
    passes: (KeptPass<SkyboxPass>, KeptPass<OpaquePass, SurfaceSettings>),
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
        let sky = self.passes.0.node(frame.plan(), &());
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
        frame.add_kept(pass, targets, node, move |ctx| {
            let shader = settings.shader;
            OpaquePass::new(
                ctx.device,
                ctx.queue,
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
    let pass = RenderPassBuilder::new("skybox")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::read_only(depth))
        .read(depth)
        .write(hdr);
    frame.add_kept(pass, targets, node, move |ctx| {
        SkyboxPass::new(ctx.device, HDR_FORMAT, depth_format)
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

/// The textures of the sun, the lamps, the probes and the air, which surfaces read to be lit.
pub(super) fn lights(t: &FrameTargets) -> [Option<TextureHandle>; 5] {
    [
        t.shadow_maps,
        t.lamp_shadow_maps,
        t.probes,
        t.reflection_probes,
        t.air,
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
    settings: SsrSettings,
    passes: KeptPass<SsrPass, SsrSettings>,
}

version!(ScreenSpaceReflections, SsrSettings);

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
        let settings = self.settings;
        let (width, height) = (frame.plan().width, frame.plan().height);
        let pass = RenderPassBuilder::new("ssr")
            .read_many([t.hdr, t.depth, normals, roughness, hiz])
            .read_many(t.reflection_probes)
            .write(t.hdr);
        let node = self.passes.node(frame.plan(), &settings);
        frame.add_kept(pass, targets, node, move |ctx| {
            SsrPass::new(ctx.device, width, height, &settings)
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
        frame.add_kept(pass, targets, node, move |ctx| {
            TransparentPass::new(ctx.device, ctx.queue, HDR_FORMAT, depth_format, shader)
        });
    }
}
