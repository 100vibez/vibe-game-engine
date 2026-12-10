//! One frame while its features add their passes.

use std::sync::{Arc, Mutex};

use wgpu::TextureUsages;

use super::node::node_callback;
use super::{CompiledPipeline, FrameTargets, PipelineBuildError, RenderWorldData};
use crate::depth_prepass::HIZ_FORMAT;
use crate::feature::Reads;
use crate::graph::{
    RenderGraph, RenderPassBuilder, RenderPassExecutionContext, TextureDesc, TextureHandle,
};
use crate::pass::{Node, PassResources, MOTION_VECTORS_FORMAT, NORMALS_FORMAT, ROUGHNESS_FORMAT};
use crate::pipeline_config::RenderPipelineConfig;

/// A pass that is made the first time it runs. A feature that keeps it hands it to the
/// frame each time the frame is put together.
pub(crate) type Slot<N> = Arc<Mutex<Option<N>>>;

/// The sizes and formats of a frame.
#[derive(Debug, Clone, Copy)]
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
}

impl FramePlan {
    fn new(config: &RenderPipelineConfig, world: &RenderWorldData) -> Self {
        let (width, height) = world.target_size;
        Self {
            width: ((width as f32) * config.output.scale).round().max(1.0) as u32,
            height: ((height as f32) * config.output.scale).round().max(1.0) as u32,
            display_width: width,
            display_height: height,
            surface_format: world.surface_format,
            depth_format: config.output.depth_format,
        }
    }
}

/// One frame while its features add their passes.
pub struct FrameBuilder {
    pub(crate) graph: RenderGraph,
    pub(crate) plan: FramePlan,
    /// What the passes of one frame give to each other.
    pub(crate) shared: Arc<Mutex<PassResources>>,
    /// The first input that a pass needed and no pass before it made.
    missing: Option<PipelineBuildError>,
}

impl FrameBuilder {
    /// Starts a frame, with the textures that every frame has and those that `reads` asks for.
    pub(crate) fn new(
        config: &RenderPipelineConfig,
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

    /// Adds a pass that works on the light at the size of the display. Its node is `node`.
    pub(crate) fn add_display<N, F>(
        &mut self,
        pass: RenderPassBuilder,
        targets: &FrameTargets,
        node: Slot<N>,
        init: F,
    ) where
        N: Node + 'static,
        F: for<'c> Fn(&RenderPassExecutionContext<'c>) -> N + Send + Sync + 'static,
    {
        let mut targets = targets.clone();
        targets.hdr = targets.display_hdr;
        self.add_with(pass, node, init, targets);
    }

    /// Adds a pass that draws into the light at the size of the display, as its target.
    pub(crate) fn add_into_display<N, F>(
        &mut self,
        pass: RenderPassBuilder,
        targets: &FrameTargets,
        init: F,
    ) where
        N: Node + 'static,
        F: for<'c> Fn(&RenderPassExecutionContext<'c>) -> N + Send + Sync + 'static,
    {
        let mut targets = targets.clone();
        targets.output = targets.display_hdr;
        self.add_with(pass, Arc::new(Mutex::new(None)), init, targets);
    }

    /// Adds a pass. Its node is made the first time the pass runs.
    pub(crate) fn add<N, F>(&mut self, pass: RenderPassBuilder, targets: &FrameTargets, init: F)
    where
        N: Node + 'static,
        F: for<'c> Fn(&RenderPassExecutionContext<'c>) -> N + Send + Sync + 'static,
    {
        self.add_kept(pass, targets, Arc::new(Mutex::new(None)), init);
    }

    /// Adds a pass whose node is `node`, which the feature keeps.
    pub(crate) fn add_kept<N, F>(
        &mut self,
        pass: RenderPassBuilder,
        targets: &FrameTargets,
        node: Slot<N>,
        init: F,
    ) where
        N: Node + 'static,
        F: for<'c> Fn(&RenderPassExecutionContext<'c>) -> N + Send + Sync + 'static,
    {
        self.add_with(pass, node, init, targets.clone());
    }

    fn add_with<N, F>(
        &mut self,
        pass: RenderPassBuilder,
        node: Slot<N>,
        init: F,
        targets: FrameTargets,
    ) where
        N: Node + 'static,
        F: for<'c> Fn(&RenderPassExecutionContext<'c>) -> N + Send + Sync + 'static,
    {
        let pass = pass.build();
        let callback = node_callback(
            pass.name.clone(),
            Arc::clone(&self.shared),
            targets,
            node,
            init,
        );
        self.graph.add_render_pass(pass, callback);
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
        Ok(CompiledPipeline {
            graph,
            resources: targets,
            frame_resources: self.shared,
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
    let hiz_pyramid = reads.depth_pyramid.then(|| {
        let usage = attachment
            | TextureUsages::STORAGE_BINDING
            | TextureUsages::COPY_DST
            | TextureUsages::COPY_SRC;
        let desc = sized(HIZ_FORMAT)
            .with_label("hiz_pyramid")
            .with_usage(usage)
            .with_mip_levels(hiz_mip_count(plan.width, plan.height));
        graph.create_texture("hiz_pyramid", desc)
    });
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
        probes: None,
        occlusion: None,
        base_color: None,
        emissive: None,
        bloom: None,
        exposure: None,
    }
}

/// The tone mapped picture that FXAA reads, at the size of the display. FXAA can be switched
/// on and off while the game runs, if it is in the configuration.
fn ldr_output(graph: &mut RenderGraph, plan: &FramePlan) -> TextureHandle {
    let (width, height) = (plan.display_width, plan.display_height);
    let desc = TextureDesc::new_2d(width, height, plan.surface_format).with_label("ldr");
    graph.create_texture("ldr_output", desc)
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
