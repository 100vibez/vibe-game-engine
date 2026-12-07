//! What the functions of the builder share while one frame is put together.

use std::sync::{Arc, Mutex};

use wgpu::TextureUsages;

use super::node::node_callback;
use super::{CompiledPipeline, PipelineBuildError, PipelineResources, RenderWorldData};
use crate::depth_prepass::HIZ_FORMAT;
use crate::graph::{
    BufferDesc, BufferHandle, RenderGraph, RenderPassBuilder, RenderPassExecutionContext,
    TextureDesc, TextureHandle,
};
use crate::kept_passes::Slot;
use crate::pass::{Node, PassResources, MOTION_VECTORS_FORMAT, NORMALS_FORMAT, ROUGHNESS_FORMAT};
use crate::pipeline_config::{
    AntiAliasingMode, DebugVisualization, PipelineTemplate, RenderPipelineConfig,
};

/// What follows from the configuration and the size, and more than one pass needs.
#[derive(Debug, Clone, Copy)]
pub(super) struct Plan {
    /// Width of the picture that is drawn, after the scale of the output.
    pub width: u32,
    /// Height of the picture that is drawn, after the scale of the output.
    pub height: u32,
    pub surface_format: wgpu::TextureFormat,
    pub depth_format: wgpu::TextureFormat,
    pub deferred: bool,
    /// Normals and roughness are written before the surfaces are lit.
    pub needs_gbuffer: bool,
    pub hiz_enabled: bool,
    pub aa_mode: AntiAliasingMode,
}

impl Plan {
    fn new(config: &RenderPipelineConfig, world: &RenderWorldData) -> Self {
        let (width, height) = world.target_size;
        let features = &config.features;
        let deferred = config.template == PipelineTemplate::Deferred;
        let contact_shadows = features.shadows && features.contact_shadows;
        let aa_mode = if features.taa {
            AntiAliasingMode::TAA
        } else if features.fxaa {
            AntiAliasingMode::FXAA
        } else {
            AntiAliasingMode::Off
        };
        Self {
            width: ((width as f32) * config.output.scale).round().max(1.0) as u32,
            height: ((height as f32) * config.output.scale).round().max(1.0) as u32,
            surface_format: world.surface_format,
            depth_format: config.output.depth_format,
            deferred,
            needs_gbuffer: deferred || features.ssao || features.ssr,
            hiz_enabled: features.ssr
                || contact_shadows
                || features.ssao
                || matches!(config.debug.mode, Some(DebugVisualization::HiZ)),
            aa_mode,
        }
    }
}

/// The buffers that hold no data and only put two passes in an order.
///
/// A pass that writes one runs before every pass that reads it.
pub(super) struct Order {
    pub shadow: Option<BufferHandle>,
    pub local_shadows: Option<BufferHandle>,
    pub indirect_light: Option<BufferHandle>,
    /// Written by the pass of depth, read by the sky and by ambient occlusion.
    pub skybox: BufferHandle,
    pub opaque: BufferHandle,
    pub transparent: BufferHandle,
    pub post: BufferHandle,
    pub ssao: Option<BufferHandle>,
    pub ssr: Option<BufferHandle>,
    pub bloom: BufferHandle,
    /// Written by the last pass that changed the picture. The next one reads it.
    pub last: BufferHandle,
    /// Says to the tone mapping that the bloom ran.
    pub bloom_tag: Option<TextureHandle>,
}

impl Order {
    fn new(graph: &mut RenderGraph, config: &RenderPipelineConfig) -> Self {
        let features = &config.features;
        let mut link = |name: &'static str| graph.create_buffer(name, BufferDesc::uniform(4));
        let shadow = features.shadows.then(|| link("order_shadow"));
        let skybox = link("order_skybox");
        let opaque = link("order_opaque");
        let transparent = link("order_transparent");
        let post = link("order_post");
        let ssao = features.ssao.then(|| link("order_ssao"));
        let ssr = features.ssr.then(|| link("order_ssr"));
        let bloom = link("order_bloom");
        Self {
            shadow,
            local_shadows: None,
            indirect_light: None,
            skybox,
            opaque,
            transparent,
            post,
            ssao,
            ssr,
            bloom,
            last: transparent,
            bloom_tag: None,
        }
    }
}

/// One frame while it is put together.
pub(super) struct Frame<'a> {
    pub graph: RenderGraph,
    pub config: &'a RenderPipelineConfig,
    pub world: &'a RenderWorldData,
    pub plan: Plan,
    pub handles: PipelineResources,
    pub order: Order,
    /// What the passes of one frame give to each other.
    pub shared: Arc<Mutex<PassResources>>,
}

impl<'a> Frame<'a> {
    pub fn new(config: &'a RenderPipelineConfig, world: &'a RenderWorldData) -> Self {
        let plan = Plan::new(config, world);
        let mut graph = RenderGraph::new();
        let handles = create_targets(&mut graph, config, &plan);
        let order = Order::new(&mut graph, config);
        Self {
            graph,
            config,
            world,
            plan,
            handles,
            order,
            shared: Arc::new(Mutex::new(PassResources::new(plan.width, plan.height))),
        }
    }

    /// Makes a buffer that puts two passes in an order.
    pub fn link(&mut self, name: &'static str) -> BufferHandle {
        self.graph.create_buffer(name, BufferDesc::uniform(4))
    }

    /// Adds a pass. Its node is made the first time the pass runs.
    pub fn add<N, F>(&mut self, pass: RenderPassBuilder, init: F)
    where
        N: Node + 'static,
        F: for<'c> Fn(&RenderPassExecutionContext<'c>) -> N + Send + Sync + 'static,
    {
        self.add_kept(pass, Arc::new(Mutex::new(None)), init);
    }

    /// Adds a pass whose node goes on from the graph before this one.
    pub fn add_kept<N, F>(&mut self, pass: RenderPassBuilder, node: Slot<N>, init: F)
    where
        N: Node + 'static,
        F: for<'c> Fn(&RenderPassExecutionContext<'c>) -> N + Send + Sync + 'static,
    {
        let pass = pass.build();
        let callback = node_callback(
            pass.name.clone(),
            Arc::clone(&self.shared),
            self.handles.clone(),
            node,
            init,
        );
        self.graph.add_render_pass(pass, callback);
    }

    pub fn finish(self) -> Result<CompiledPipeline, PipelineBuildError> {
        let graph = self
            .graph
            .compile()
            .map_err(|err| PipelineBuildError::GraphCompileFailed(err.to_string()))?;
        Ok(CompiledPipeline {
            graph,
            resources: self.handles,
            frame_resources: self.shared,
        })
    }
}

/// Makes the textures that more than one pass uses.
fn create_targets(
    graph: &mut RenderGraph,
    config: &RenderPipelineConfig,
    plan: &Plan,
) -> PipelineResources {
    let output = graph.import_texture_placeholder("output");
    let depth = graph.import_texture_placeholder("depth");
    let hdr = graph.import_texture_placeholder("hdr");
    let sized = |format| TextureDesc::new_2d(plan.width, plan.height, format);
    let attachment = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;

    let motion_vectors = config.features.taa.then(|| {
        let desc = sized(MOTION_VECTORS_FORMAT)
            .with_label("motion_vectors")
            .with_usage(attachment | TextureUsages::STORAGE_BINDING);
        graph.create_texture("motion_vectors", desc)
    });
    // FXAA can be switched on and off while the game runs, if it is in the configuration.
    let ldr_output = config.features.fxaa.then(|| {
        let desc = sized(plan.surface_format).with_label("ldr");
        graph.create_texture("ldr_output", desc)
    });
    let hiz_pyramid = plan.hiz_enabled.then(|| {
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
    let normals = plan.needs_gbuffer.then(|| {
        let desc = sized(NORMALS_FORMAT)
            .with_label("normals")
            .with_usage(attachment);
        graph.create_texture("normals", desc)
    });
    let roughness = plan.needs_gbuffer.then(|| {
        let desc = sized(ROUGHNESS_FORMAT)
            .with_label("roughness")
            .with_usage(attachment);
        graph.create_texture("roughness", desc)
    });

    PipelineResources {
        output,
        hdr,
        depth,
        hiz_pyramid,
        motion_vectors,
        ldr_output,
        normals,
        roughness,
    }
}

fn hiz_mip_count(width: u32, height: u32) -> u32 {
    let max_dim = width.max(height).max(1);
    (max_dim as f32).log2().floor() as u32 + 1
}
