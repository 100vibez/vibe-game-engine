//! One frame while its features add their passes.

use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use wgpu::TextureUsages;

use super::making::{PassGpu, PassMakers, Unmade};
use super::node::{compute_callback, render_callback, Declared, PassParts};
use super::{CompiledPipeline, FrameTargets, PipelineBuildError, RenderWorldData};
use crate::depth_prepass::HIZ_FORMAT;
use crate::feature::{Reads, RenderFeature};
use crate::graph::{
    BufferHandle, ComputePassBuilder, RenderGraph, RenderPassBuilder, TextureDesc, TextureHandle,
};
use crate::pass::{
    Node, NodeContext, NodeError, PassResources, HDR_FORMAT, MOTION_VECTORS_FORMAT, NORMALS_FORMAT,
    ROUGHNESS_FORMAT,
};
use crate::pipeline_config::RenderConfig;
use crate::slots::Smoothing;

/// The node of a pass, made the first time the pass runs. A feature that keeps it hands it to
/// the frame each time the frame is put together.
pub type KeptNode<N> = Arc<Mutex<Option<N>>>;

/// The pass of a feature, kept while the frame keeps its sizes and the feature its settings.
///
/// A pass owns its pipelines and its textures. Its bind groups do not belong to it: they are
/// made again when the frame is put together again (`KeptBindGroups`), so the pass can go on in
/// that frame. When the sizes or the settings change, the next frame makes a new one.
pub struct KeptPass<N, S = ()> {
    node: KeptNode<N>,
    made_for: Option<(FramePlan, S)>,
}

impl<N, S> Default for KeptPass<N, S> {
    fn default() -> Self {
        Self {
            node: Arc::new(Mutex::new(None)),
            made_for: None,
        }
    }
}

impl<N, S: PartialEq + Clone> KeptPass<N, S> {
    /// The pass for a frame of `plan`, made with `settings`.
    pub fn node(&mut self, plan: FramePlan, settings: &S) -> KeptNode<N> {
        let same = self
            .made_for
            .as_ref()
            .is_some_and(|(made, with)| *made == plan && with == settings);
        if !same {
            self.node = Arc::new(Mutex::new(None));
            self.made_for = Some((plan, settings.clone()));
        }
        Arc::clone(&self.node)
    }
}

/// A version of a slot: a feature that is made from its settings, and told new ones while it
/// stays chosen.
pub trait Version: RenderFeature + Sized {
    /// The settings of this version.
    type Settings;

    /// The feature, when its version is chosen.
    fn new(settings: Self::Settings) -> Self;

    /// New settings while the version stays chosen. The feature keeps what it made, as far as
    /// the settings allow.
    fn configure(&mut self, settings: Self::Settings);
}

/// The sizes and formats of a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FramePlan {
    /// Width of the picture that is drawn, after the scale of the output.
    pub width: u32,
    /// Height of the picture that is drawn, after the scale of the output.
    pub height: u32,
    /// Width of the display. Exposure, bloom, tone mapping and the interface work at it.
    pub display_width: u32,
    /// Height of the display.
    pub display_height: u32,
    /// The format of the display.
    pub surface_format: wgpu::TextureFormat,
    /// The format of depth.
    pub depth_format: wgpu::TextureFormat,
    /// The colour around the picture when it is shown by a whole factor with the nearest pixel
    /// ([`Smoothing::FixedView`]). `None` when it is scaled with a linear filter.
    pub border: Option<[u8; 3]>,
}

impl FramePlan {
    fn new(config: &RenderConfig, world: &RenderWorldData) -> Self {
        let (width, height) = config.render_size(world.target_size);
        let border = match config.smoothing {
            Smoothing::FixedView(view) => Some(view.border),
            _ => None,
        };
        Self {
            width,
            height,
            display_width: world.target_size.0,
            display_height: world.target_size.1,
            surface_format: world.surface_format,
            depth_format: config.output.depth_format,
            border,
        }
    }
}

/// One frame while its features add their passes.
pub struct FrameBuilder {
    graph: RenderGraph,
    plan: FramePlan,
    /// What the passes of one frame give to each other.
    shared: Arc<Mutex<PassResources>>,
    /// The first input that a pass needed and no pass before it made.
    missing: Option<PipelineBuildError>,
    /// The handles of the textures that the engine brings to the frame, before any feature
    /// put another picture in their place.
    imported: FrameTargets,
    makers: PassMakers,
}

impl FrameBuilder {
    /// Starts a frame, with the textures that every frame has and those that `reads` asks for.
    pub(crate) fn new(
        config: &RenderConfig,
        world: &RenderWorldData,
        reads: Reads,
    ) -> (Self, FrameTargets) {
        let plan = FramePlan::new(config, world);
        let mut graph = RenderGraph::new();
        let targets = create_targets(&mut graph, &plan, reads);
        let frame = Self {
            graph,
            plan,
            shared: Arc::new(Mutex::new(PassResources::new(plan.width, plan.height))),
            missing: None,
            imported: targets.clone(),
            makers: PassMakers::default(),
        };
        (frame, targets)
    }

    /// The sizes and formats of this frame.
    #[must_use]
    pub fn plan(&self) -> FramePlan {
        self.plan
    }

    /// What `pass` needs as its `input`. If no pass before it made that, the frame is not put
    /// together, and the error says which pass needed what.
    pub fn need<T>(
        &mut self,
        pass: &'static str,
        input: &'static str,
        made: Option<T>,
    ) -> Option<T> {
        if made.is_none() && self.missing.is_none() {
            self.missing = Some(PipelineBuildError::MissingInput { pass, input });
        }
        made
    }

    /// A texture like the light of the scene at the render size, for a feature that draws a
    /// new picture and puts it in the place of the old one ([`FrameTargets::replace_picture`]).
    #[must_use]
    pub fn picture_desc(&self) -> TextureDesc<'static> {
        let copies = TextureUsages::COPY_SRC | TextureUsages::COPY_DST;
        let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | copies;
        TextureDesc::new_2d(self.plan.width, self.plan.height, HDR_FORMAT).with_usage(usage)
    }

    /// A texture like the tone mapped picture, at the size of the display, for a feature after
    /// tone mapping that puts a new one at `targets.ldr_output`.
    #[must_use]
    pub fn tone_mapped_desc(&self) -> TextureDesc<'static> {
        tone_mapped(&self.plan)
    }

    /// Makes a texture that lives for this frame. The graph makes it before the first pass that
    /// uses it and may give its memory to another texture after the last.
    pub fn create_texture(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        desc: TextureDesc<'static>,
    ) -> TextureHandle {
        self.graph.create_texture(name, desc)
    }

    /// Declares a texture that a pass makes and keeps. The pass gives its view with
    /// [`PassResources::give`], and the graph runs the passes that read it after that one.
    pub fn declare_texture(&mut self, name: impl Into<Cow<'static, str>>) -> TextureHandle {
        self.graph.declare_pass_texture(name)
    }

    /// Declares a buffer that a pass makes and keeps, as [`Self::declare_texture`] does for a
    /// texture.
    pub fn declare_buffer(&mut self, name: impl Into<Cow<'static, str>>) -> BufferHandle {
        self.graph.declare_pass_buffer(name)
    }

    /// Adds a pass. `init` makes its node before it runs the first time, also on another
    /// thread ([`PassMakers`]), and `run` draws with the node in every frame.
    ///
    /// The node is kept while the feature keeps `node`, across frames that are put together
    /// again. `run` is made again with each of them, so it holds the handles of this frame:
    /// a node cannot keep handles, which are numbered again each time.
    pub fn add_pass<N, F, R>(
        &mut self,
        pass: RenderPassBuilder,
        targets: &FrameTargets,
        node: KeptNode<N>,
        init: F,
        run: R,
    ) where
        N: Send + 'static,
        F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
        R: Fn(&N, &mut NodeContext<'_>, &PassResources) -> Result<(), NodeError>
            + Send
            + Sync
            + 'static,
    {
        self.add_render(pass, targets, node, init, (run, |_, _| None));
    }

    /// Adds a pass, with what its node needs beyond what `init` makes ([`Node::unmade`]).
    fn add_render<N, F, R>(
        &mut self,
        pass: RenderPassBuilder,
        targets: &FrameTargets,
        node: KeptNode<N>,
        init: F,
        (run, more): (R, fn(&N, &PassResources) -> Option<Unmade>),
    ) where
        N: Send + 'static,
        F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
        R: Fn(&N, &mut NodeContext<'_>, &PassResources) -> Result<(), NodeError>
            + Send
            + Sync
            + 'static,
    {
        let pass = pass.build();
        let outputs = pass.output_textures();
        let handles = pass.read_textures.iter().chain(&outputs);
        let init = Arc::new(init);
        let name = pass.name.clone().into_owned();
        self.makers
            .add(name, Arc::clone(&node), Arc::clone(&init), more);
        let parts = self.parts(pass.name.clone(), handles, targets.clone(), node, run);
        self.graph
            .add_render_pass(pass, render_callback(parts, init));
    }

    /// Adds a pass whose node reads only the fixed fields of [`PassResources`]: `add_pass`
    /// with the node's own [`Node::run`].
    pub fn add_kept<N, F>(
        &mut self,
        pass: RenderPassBuilder,
        targets: &FrameTargets,
        node: KeptNode<N>,
        init: F,
    ) where
        N: Node + 'static,
        F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
    {
        let run = |node: &N, ctx: &mut NodeContext<'_>, resources: &PassResources| {
            node.run(ctx, resources)
        };
        self.add_render(pass, targets, node, init, (run, N::unmade));
    }

    /// Adds a pass that works on the light at the size of the display. Its node is `node`.
    pub fn add_display<N, F>(
        &mut self,
        pass: RenderPassBuilder,
        targets: &FrameTargets,
        node: KeptNode<N>,
        init: F,
    ) where
        N: Node + 'static,
        F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
    {
        let mut targets = targets.clone();
        targets.hdr = targets.display_hdr;
        self.add_kept(pass, &targets, node, init);
    }

    /// Adds a pass that draws into the light at the size of the display, as its target.
    pub fn add_into_display<N, F>(
        &mut self,
        pass: RenderPassBuilder,
        targets: &FrameTargets,
        node: KeptNode<N>,
        init: F,
    ) where
        N: Node + 'static,
        F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
    {
        let mut targets = targets.clone();
        targets.output = targets.display_hdr;
        self.add_kept(pass, &targets, node, init);
    }

    /// Adds a compute pass, as [`Self::add_pass`] adds a render pass.
    pub fn add_compute<N, F, R>(
        &mut self,
        pass: ComputePassBuilder,
        targets: &FrameTargets,
        node: KeptNode<N>,
        init: F,
        run: R,
    ) where
        N: Send + 'static,
        F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
        R: Fn(&N, &mut NodeContext<'_>, &PassResources) -> Result<(), NodeError>
            + Send
            + Sync
            + 'static,
    {
        let pass = pass.build();
        let handles = pass.read_textures.iter().chain(&pass.write_textures);
        let init = Arc::new(init);
        let name = pass.name.clone().into_owned();
        self.makers
            .add(name, Arc::clone(&node), Arc::clone(&init), |_, _| None);
        let parts = self.parts(pass.name.clone(), handles, targets.clone(), node, run);
        self.graph
            .add_compute_pass(pass, compute_callback(parts, init));
    }

    /// What every pass is run with: the textures that it declares, by their names.
    fn parts<'h, N, R>(
        &self,
        name: Cow<'static, str>,
        handles: impl Iterator<Item = &'h TextureHandle>,
        targets: FrameTargets,
        node: KeptNode<N>,
        run: R,
    ) -> PassParts<N, R> {
        let declared: Declared = handles
            .map(|&handle| {
                let name = self.graph.get_texture_name(handle).unwrap_or("a texture");
                (handle, name.to_owned())
            })
            .collect();
        PassParts {
            name,
            shared: Arc::clone(&self.shared),
            handles: targets,
            declared: Arc::new(declared),
            node,
            bind_groups: Mutex::new(None),
            run,
        }
    }

    pub(crate) fn finish(
        self,
        targets: FrameTargets,
    ) -> Result<CompiledPipeline, PipelineBuildError> {
        if let Some(missing) = self.missing {
            return Err(missing);
        }
        let graph = self
            .graph
            .compile()
            .map_err(|err| PipelineBuildError::GraphCompileFailed(err.to_string()))?;
        // The engine hands its textures to the graph by these handles.
        let imported = self.imported;
        let resources = FrameTargets {
            output: imported.output,
            hdr: imported.hdr,
            display_hdr: imported.display_hdr,
            depth: imported.depth,
            ..targets
        };
        Ok(CompiledPipeline {
            graph,
            resources,
            frame_resources: self.shared,
            makers: self.makers,
        })
    }
}

/// Makes the textures that more than one pass uses.
fn create_targets(graph: &mut RenderGraph, plan: &FramePlan, reads: Reads) -> FrameTargets {
    let output = graph.import_texture_placeholder("output");
    let depth = graph.import_texture_placeholder("depth");
    let hdr = graph.import_texture_placeholder("hdr");
    let display_hdr = display_hdr(graph, plan, hdr);
    let sized = |format| TextureDesc::new_2d(plan.width, plan.height, format);
    let attachment = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;

    let motion_vectors = reads.motion.then(|| {
        let desc = sized(MOTION_VECTORS_FORMAT)
            .with_label("motion_vectors")
            .with_usage(attachment | TextureUsages::STORAGE_BINDING);
        graph.create_texture("motion_vectors", desc)
    });
    let ldr_output = reads.tone_mapped.then(|| ldr_output(graph, plan));
    let hiz_pyramid = reads.depth_pyramid.then(|| hiz_pyramid(graph, plan));
    let [normals, roughness] =
        [("normals", NORMALS_FORMAT), ("roughness", ROUGHNESS_FORMAT)].map(|(name, format)| {
            let desc = sized(format).with_label(name).with_usage(attachment);
            reads.normals.then(|| graph.create_texture(name, desc))
        });

    FrameTargets {
        output,
        hdr,
        display_hdr,
        depth,
        hiz_pyramid,
        motion_vectors,
        ldr_output,
        normals,
        roughness,
        shadow_maps: None,
        cascades: None,
        lamp_shadow_maps: None,
        lamp_shadows: None,
        ray_shadows: None,
        probes: None,
        reflection_probes: None,
        air: None,
        occlusion: None,
        volume_light: None,
        base_color: None,
        emissive: None,
        bloom: None,
        exposure: None,
        local_exposure: None,
    }
}

/// The pyramid of depth, for the passes that march a ray over the picture.
fn hiz_pyramid(graph: &mut RenderGraph, plan: &FramePlan) -> TextureHandle {
    let usage = TextureUsages::RENDER_ATTACHMENT
        | TextureUsages::TEXTURE_BINDING
        | TextureUsages::STORAGE_BINDING
        | TextureUsages::COPY_DST
        | TextureUsages::COPY_SRC;
    let desc = TextureDesc::new_2d(plan.width, plan.height, HIZ_FORMAT)
        .with_label("hiz_pyramid")
        .with_usage(usage)
        .with_mip_levels(hiz_mip_count(plan.width, plan.height));
    graph.create_texture("hiz_pyramid", desc)
}

/// The tone mapped picture that FXAA reads, at the size of the display. FXAA can be switched
/// on and off while the game runs, if it is in the configuration.
fn ldr_output(graph: &mut RenderGraph, plan: &FramePlan) -> TextureHandle {
    graph.create_texture("ldr_output", tone_mapped(plan).with_label("ldr"))
}

fn tone_mapped(plan: &FramePlan) -> TextureDesc<'static> {
    let (width, height) = (plan.display_width, plan.display_height);
    TextureDesc::new_2d(width, height, plan.surface_format)
}

/// Light at the size of the display. The same as the light that is drawn, if the sizes agree.
fn display_hdr(graph: &mut RenderGraph, plan: &FramePlan, hdr: TextureHandle) -> TextureHandle {
    if (plan.width, plan.height) == (plan.display_width, plan.display_height) {
        return hdr;
    }
    graph.import_texture_placeholder("display_hdr")
}

fn hiz_mip_count(width: u32, height: u32) -> u32 {
    let max_dim = width.max(height).max(1);
    (max_dim as f32).log2().floor() as u32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_is_kept_while_the_sizes_and_its_settings_stay() {
        let plan = FramePlan {
            width: 640,
            height: 360,
            display_width: 640,
            display_height: 360,
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
            depth_format: wgpu::TextureFormat::Depth32Float,
            border: None,
        };
        let mut kept: KeptPass<u32, f32> = KeptPass::default();
        let first = kept.node(plan, &1.0);
        assert!(Arc::ptr_eq(&first, &kept.node(plan, &1.0)), "the same");

        let other_settings = kept.node(plan, &2.0);
        assert!(!Arc::ptr_eq(&first, &other_settings), "other settings");
        let larger = FramePlan {
            width: 1280,
            ..plan
        };
        assert!(
            !Arc::ptr_eq(&other_settings, &kept.node(larger, &2.0)),
            "another size"
        );
    }
}
