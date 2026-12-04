//! Render graph pipeline builder interfaces.
//!
//! The pipeline builder translates a validated configuration into a render graph
//! definition and compiles it into an executable graph.

use thiserror::Error;

use crate::depth_prepass::{HizPyramidPipeline, HIZ_FORMAT};
use crate::graph::{
    BufferDesc, CompiledGraph, ComputePassBuilder, DepthAttachmentDesc, RenderGraph,
    RenderPassBuilder, RenderPassExecutionContext, TextureDesc, TextureHandle,
};
use crate::kept_passes::KeptPasses;
use crate::pass::{
    resources, AAPass, BloomPass, DepthDebugPass, DepthPrepass, ExposurePass, GBufferPass,
    HizDebugPass, IndirectLightPass, LocalShadowPass, MotionVectorsPass, Node, NodeContext,
    NodeError, OpaquePass, OverdrawDebugPass, PassResources, ShadowDebugPass, ShadowPass,
    SkyboxPass, SsaoPass, SsrPass, TemporalPass, TonemapPass, TransparentPass, HDR_FORMAT,
    MOTION_VECTORS_FORMAT, NORMALS_FORMAT, ROUGHNESS_FORMAT,
};
use crate::pipeline_config::{ConfigError, PipelineTemplate, QualityTier, RenderPipelineConfig};
use crate::settings::{AntiAliasingMode, DebugVisualization};
use crate::settings::{BloomSettings, ShadowSettings};
use crate::ssr::SsrSettings;
use std::sync::{Arc, Mutex, OnceLock};
use wgpu::TextureUsages;

/// Minimal extracted render data required by pipeline builders.
///
/// This is a placeholder to keep builder interfaces stable while the
/// render world extraction is migrated to a dedicated render world.
#[derive(Debug, Clone)]
pub struct RenderWorldData {
    pub frame_index: u64,
    pub target_size: (u32, u32),
    pub surface_format: wgpu::TextureFormat,
    /// Passes of the graph before this one that go on.
    pub kept: KeptPasses,
}

impl Default for RenderWorldData {
    fn default() -> Self {
        Self {
            frame_index: 0,
            target_size: (0, 0),
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
            kept: KeptPasses::default(),
        }
    }
}

/// Compiled pipeline output from a builder.
pub struct CompiledPipeline {
    pub graph: CompiledGraph,
    pub resources: PipelineResources,
    pub frame_resources: Arc<Mutex<PassResources>>,
}

/// Key resource handles produced by a pipeline build.
#[derive(Debug, Clone)]
pub struct PipelineResources {
    pub output: TextureHandle,
    pub hdr: TextureHandle,
    pub depth: TextureHandle,
    pub hiz_pyramid: Option<TextureHandle>,
    pub motion_vectors: Option<TextureHandle>,
    pub ldr_output: Option<TextureHandle>,
    pub history: Vec<TextureHandle>,
    /// View-space normals texture (for SSAO, SSR).
    pub normals: Option<TextureHandle>,
    /// Material roughness texture (for SSR).
    pub roughness: Option<TextureHandle>,
}

/// Errors returned while building a render pipeline.
#[derive(Debug, Error)]
pub enum PipelineBuildError {
    #[error("invalid pipeline config: {0}")]
    InvalidConfig(#[from] ConfigError),
    #[error("graph compilation failed: {0}")]
    GraphCompileFailed(String),
    #[error("pipeline builder not implemented")]
    NotImplemented,
    #[error("invalid target size {0}x{1}")]
    InvalidTargetSize(u32, u32),
}

/// Builder interface for render pipelines.
pub trait PipelineBuilder {
    fn build(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        config: &RenderPipelineConfig,
        world: &RenderWorldData,
    ) -> Result<CompiledPipeline, PipelineBuildError>;
}

/// Forward+ pipeline builder skeleton.
#[derive(Debug, Default)]
pub struct ForwardPlusBuilder;

impl PipelineBuilder for ForwardPlusBuilder {
    fn build(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        config: &RenderPipelineConfig,
        world: &RenderWorldData,
    ) -> Result<CompiledPipeline, PipelineBuildError> {
        build_forward_plus_pipeline(config, world)
    }
}

fn build_forward_plus_pipeline(
    config: &RenderPipelineConfig,
    world: &RenderWorldData,
) -> Result<CompiledPipeline, PipelineBuildError> {
    config.validate()?;

    let (width, height) = world.target_size;
    if width == 0 || height == 0 {
        return Err(PipelineBuildError::InvalidTargetSize(width, height));
    }

    world.kept.prepare(config);

    let scaled_width = ((width as f32) * config.output.scale).round().max(1.0) as u32;
    let scaled_height = ((height as f32) * config.output.scale).round().max(1.0) as u32;

    let mut graph = RenderGraph::new();
    let surface_format = world.surface_format;
    let depth_format = config.output.depth_format;

    let output = graph.import_texture_placeholder("output");
    let depth = graph.import_texture_placeholder("depth");
    let hdr = graph.import_texture_placeholder("hdr");

    let mut motion_vectors = None;
    let mut ldr_output = None;
    let mut history = Vec::new();

    let temporal_enabled = config.temporal.enabled || config.features.taa;
    if temporal_enabled {
        let motion_desc = TextureDesc::new_2d(scaled_width, scaled_height, MOTION_VECTORS_FORMAT)
            .with_label("motion_vectors")
            .with_usage(
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::STORAGE_BINDING,
            );
        motion_vectors = Some(graph.create_texture("motion_vectors", motion_desc));

        let history_usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;

        for index in 0..config.temporal.history_length {
            let name = format!("history_{index}");
            let desc = TextureDesc::hdr_target(scaled_width, scaled_height)
                .with_label("history")
                .with_usage(history_usage);
            history.push(graph.create_texture(name, desc));
        }
    }

    let aa_mode = if config.features.taa {
        AntiAliasingMode::TAA
    } else if config.features.fxaa {
        AntiAliasingMode::FXAA
    } else {
        AntiAliasingMode::Off
    };
    // FXAA can be switched on and off while the game runs, if it is in the configuration.
    if config.features.fxaa {
        let desc =
            TextureDesc::new_2d(scaled_width, scaled_height, surface_format).with_label("ldr");
        ldr_output = Some(graph.create_texture("ldr_output", desc));
    }

    // GBuffer is needed for SSAO and SSR (provides normals and roughness)
    let deferred = config.template == PipelineTemplate::Deferred;
    let needs_gbuffer = deferred || config.features.ssao || config.features.ssr;

    let contact_shadows = config.features.shadows && config.features.contact_shadows;
    let hiz_enabled = config.features.ssr
        || contact_shadows
        || config.features.ssao
        || matches!(config.debug.mode, Some(DebugVisualization::HiZ))
        || matches!(
            std::env::var("VIBE_DEBUG_MODE")
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "hiz"
        );
    let hiz_pyramid = if hiz_enabled {
        let hiz_desc = TextureDesc::new_2d(scaled_width, scaled_height, HIZ_FORMAT)
            .with_label("hiz_pyramid")
            .with_usage(
                TextureUsages::TEXTURE_BINDING
                    | TextureUsages::STORAGE_BINDING
                    | TextureUsages::RENDER_ATTACHMENT
                    | TextureUsages::COPY_DST
                    | TextureUsages::COPY_SRC,
            )
            .with_mip_levels(hiz_mip_count(scaled_width, scaled_height));
        Some(graph.create_texture("hiz_pyramid", hiz_desc))
    } else {
        None
    };

    // Create normals texture when GBuffer is needed
    let normals = if needs_gbuffer {
        let normals_desc = TextureDesc::new_2d(scaled_width, scaled_height, NORMALS_FORMAT)
            .with_label("normals")
            .with_usage(TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING);
        Some(graph.create_texture("normals", normals_desc))
    } else {
        None
    };

    // Create roughness texture when GBuffer is needed
    let roughness = if needs_gbuffer {
        let roughness_desc = TextureDesc::new_2d(scaled_width, scaled_height, ROUGHNESS_FORMAT)
            .with_label("roughness")
            .with_usage(TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING);
        Some(graph.create_texture("roughness", roughness_desc))
    } else {
        None
    };

    let pipeline_resources = PipelineResources {
        output,
        hdr,
        depth,
        hiz_pyramid,
        motion_vectors,
        ldr_output,
        history,
        normals,
        roughness,
    };

    let frame_resources = Arc::new(Mutex::new(PassResources::new(scaled_width, scaled_height)));

    let order_shadow = if config.features.shadows {
        Some(graph.create_buffer("order_shadow", BufferDesc::uniform(4)))
    } else {
        None
    };
    let order_skybox = graph.create_buffer("order_skybox", BufferDesc::uniform(4));
    let order_opaque = graph.create_buffer("order_opaque", BufferDesc::uniform(4));
    let order_transparent = graph.create_buffer("order_transparent", BufferDesc::uniform(4));
    let order_post = graph.create_buffer("order_post", BufferDesc::uniform(4));
    let order_ssao = if config.features.ssao {
        Some(graph.create_buffer("order_ssao", BufferDesc::uniform(4)))
    } else {
        None
    };
    let order_ssr = if config.features.ssr {
        Some(graph.create_buffer("order_ssr", BufferDesc::uniform(4)))
    } else {
        None
    };
    let order_bloom = graph.create_buffer("order_bloom", BufferDesc::uniform(4));

    if config.features.shadows {
        let shadow_settings = ShadowSettings {
            enabled: true,
            csm: config.quality.shadows.csm_config(),
            ..Default::default()
        };
        let shadow_node = Arc::new(Mutex::new(None::<ShadowPass>));
        let shadow_builder = RenderPassBuilder::new("shadows").write_buffer(
            order_shadow.expect("shadow order buffer should exist when shadows are enabled"),
        );
        let shadow_pass = shadow_builder.build();
        graph.add_render_pass(
            shadow_pass,
            make_node_callback(
                "shadows",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                shadow_node,
                move |ctx| ShadowPass::new(ctx.device, ctx.queue, &shadow_settings),
            ),
        );
    }

    let order_local_shadows = if config.features.shadows {
        let order = graph.create_buffer("order_local_shadows", BufferDesc::uniform(4));
        let resolution = config.quality.shadows.local_shadow_resolution();
        let node = Arc::new(Mutex::new(None::<LocalShadowPass>));
        graph.add_render_pass(
            RenderPassBuilder::new("local_shadows")
                .write_buffer(order)
                .build(),
            make_node_callback(
                "local_shadows",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                node,
                move |ctx| LocalShadowPass::new(ctx.device, ctx.queue, resolution),
            ),
        );
        Some(order)
    } else {
        None
    };

    let order_indirect_light = config.features.indirect_light.then(|| {
        let order = graph.create_buffer("order_indirect_light", BufferDesc::uniform(4));
        let node = Arc::clone(&world.kept.indirect_light);
        graph.add_render_pass(
            RenderPassBuilder::new("indirect_light")
                .write_buffer(order)
                .build(),
            make_node_callback(
                "indirect_light",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                node,
                move |ctx| IndirectLightPass::new(ctx.device),
            ),
        );
        order
    });

    // Use GBuffer pass when SSAO or SSR is enabled (provides normals + roughness)
    // Otherwise use simple depth prepass
    if needs_gbuffer {
        let gbuffer_node = Arc::new(Mutex::new(None::<GBufferPass>));
        let normals_handle = normals.expect("normals handle should exist when GBuffer is needed");
        let roughness_handle =
            roughness.expect("roughness handle should exist when GBuffer is needed");
        let mut gbuffer_builder = RenderPassBuilder::new("gbuffer")
            .set_depth_attachment_desc(DepthAttachmentDesc::clear(depth))
            .write(depth)
            .write(normals_handle)
            .write(roughness_handle)
            .write_buffer(order_skybox);
        if let Some(order_shadow) = order_shadow {
            gbuffer_builder = gbuffer_builder.read_buffer(order_shadow);
        }
        let gbuffer_pass = gbuffer_builder.build();
        graph.add_render_pass(
            gbuffer_pass,
            make_node_callback(
                "gbuffer",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                gbuffer_node,
                move |ctx| {
                    GBufferPass::new(
                        ctx.device,
                        ctx.queue,
                        scaled_width,
                        scaled_height,
                        hiz_enabled,
                        depth_format,
                        deferred,
                    )
                },
            ),
        );
    } else {
        let depth_prepass_node = Arc::new(Mutex::new(None::<DepthPrepass>));
        let mut depth_prepass_builder = RenderPassBuilder::new("depth_prepass")
            .set_depth_attachment_desc(DepthAttachmentDesc::clear(depth))
            .write(depth)
            .write_buffer(order_skybox);
        if let Some(order_shadow) = order_shadow {
            depth_prepass_builder = depth_prepass_builder.read_buffer(order_shadow);
        }
        let depth_prepass = depth_prepass_builder.build();
        graph.add_render_pass(
            depth_prepass,
            make_node_callback(
                "depth_prepass",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                depth_prepass_node,
                move |ctx| {
                    DepthPrepass::new(
                        ctx.device,
                        scaled_width,
                        scaled_height,
                        hiz_enabled,
                        depth_format,
                    )
                },
            ),
        );
    }

    // Add motion vectors pass when TAA is enabled
    if config.features.taa {
        if let Some(motion_handle) = motion_vectors {
            let motion_vectors_node = Arc::new(Mutex::new(None::<MotionVectorsPass>));
            let motion_pass = ComputePassBuilder::new("motion_vectors")
                .read(depth)
                .write(motion_handle)
                .build();
            graph.add_compute_pass(motion_pass, {
                let frame_resources = Arc::clone(&frame_resources);
                let pipeline_resources = pipeline_resources.clone();
                move |ctx| {
                    let resources = frame_resources
                        .lock()
                        .expect("graph frame resources lock poisoned");

                    let mut node_guard = motion_vectors_node
                        .lock()
                        .expect("motion vectors node lock poisoned");
                    if node_guard.is_none() {
                        *node_guard = Some(MotionVectorsPass::new(
                            ctx.device,
                            ctx.queue,
                            scaled_width,
                            scaled_height,
                        ));
                    }

                    let node = node_guard
                        .as_ref()
                        .expect("motion vectors pass should be initialized");

                    // Get depth texture from resources
                    let Some(depth_resource) = ctx.get_texture_resource(pipeline_resources.depth)
                    else {
                        log::warn!("Motion vectors pass missing depth texture");
                        return;
                    };
                    let depth_view = Arc::clone(&depth_resource.view);

                    // Add depth to PassResources for the pass to use
                    resources.add_texture_output(resources::DEPTH, depth_view);

                    if let Some(motion_resource) = ctx
                        .get_texture_resource(motion_handle)
                        .map(|resource| Arc::clone(&resource.view))
                    {
                        resources.add_texture_output(resources::MOTION_VECTORS, motion_resource);
                    }

                    let mut node_ctx = NodeContext {
                        device: ctx.device,
                        queue: ctx.queue,
                        encoder: ctx.encoder,
                        frame_index: resources.frame_index,
                        delta_time: resources.delta_time,
                        surface_format: resources.surface_format,
                    };

                    if let Err(err) = node.run(&mut node_ctx, &resources) {
                        log::warn!("Motion vectors pass failed: {}", err);
                    }
                }
            });
        }
    }

    if let Some(hiz_handle) = pipeline_resources.hiz_pyramid {
        let hiz_pipeline = Arc::new(Mutex::new(None::<HizPyramidPipeline>));
        let hiz_pass = ComputePassBuilder::new("hiz_generate")
            .read(depth)
            .write(hiz_handle)
            .build();
        graph.add_compute_pass(hiz_pass, move |ctx| {
            let mut pipeline_guard = hiz_pipeline
                .lock()
                .expect("graph hiz pipeline lock poisoned");
            if pipeline_guard.is_none() {
                *pipeline_guard = Some(HizPyramidPipeline::new(ctx.device));
            }
            let pipeline = pipeline_guard
                .as_ref()
                .expect("hiz pipeline should be initialized");

            let Some(depth_resource) = ctx.get_texture_resource(depth) else {
                log::warn!("Render graph pass 'hiz_generate' missing depth view");
                return;
            };
            let depth_view = Arc::clone(&depth_resource.view);
            let Some(hiz_resource) = ctx.get_texture_resource(hiz_handle) else {
                log::warn!("Render graph pass 'hiz_generate' missing hiz resource");
                return;
            };
            let Some(hiz_texture) = hiz_resource.texture.as_ref().map(Arc::clone) else {
                log::warn!("Render graph pass 'hiz_generate' missing hiz texture handle");
                return;
            };

            pipeline.generate_from_texture(
                ctx.encoder,
                ctx.device,
                ctx.queue,
                depth_view.as_ref(),
                hiz_texture.as_ref(),
                scaled_width,
                scaled_height,
            );
        });
    }

    // Ambient occlusion dims indirect light, so it runs before the opaque pass.
    if let Some(ssao_order) = order_ssao {
        let ssao_settings = config.quality.ssao.ssao_settings();
        let ssao_node = Arc::new(Mutex::new(None::<SsaoPass>));
        let mut ssao_builder = RenderPassBuilder::new("ssao")
            .read(depth)
            .read_buffer(order_skybox)
            .write_buffer(ssao_order);
        if let Some(normals_handle) = normals {
            ssao_builder = ssao_builder.read(normals_handle);
        }
        graph.add_render_pass(
            ssao_builder.build(),
            make_node_callback(
                "ssao",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                ssao_node,
                move |ctx| SsaoPass::new(ctx.device, scaled_width, scaled_height, &ssao_settings),
            ),
        );
    }

    let skybox_node = Arc::new(Mutex::new(None::<SkyboxPass>));
    let skybox_pass = RenderPassBuilder::new("skybox")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::read_only(depth))
        .write(hdr)
        .read_buffer(order_skybox)
        .write_buffer(order_opaque)
        .build();
    graph.add_render_pass(
        skybox_pass,
        make_node_callback(
            "skybox",
            Arc::clone(&frame_resources),
            pipeline_resources.clone(),
            skybox_node,
            move |ctx| SkyboxPass::new(ctx.device, HDR_FORMAT, depth_format),
        ),
    );

    let opaque_node = Arc::new(Mutex::new(None::<OpaquePass>));
    let mut opaque_builder = RenderPassBuilder::new("opaque")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::load(depth))
        .write_many([hdr, depth])
        .read_buffer(order_opaque)
        .write_buffer(order_transparent);
    if let Some(ssao_order) = order_ssao {
        opaque_builder = opaque_builder.read_buffer(ssao_order);
    }
    for order in [order_local_shadows, order_indirect_light]
        .into_iter()
        .flatten()
    {
        opaque_builder = opaque_builder.read_buffer(order);
    }
    let opaque_pass = opaque_builder.build();
    graph.add_render_pass(
        opaque_pass,
        make_node_callback(
            "opaque",
            Arc::clone(&frame_resources),
            pipeline_resources.clone(),
            opaque_node,
            move |ctx| OpaquePass::new(ctx.device, ctx.queue, HDR_FORMAT, depth_format, deferred),
        ),
    );

    let mut post_order = order_transparent;
    if config.features.ssr {
        let mut ssr_settings = match config.quality.ssr {
            QualityTier::Low => SsrSettings::low(),
            QualityTier::Medium => SsrSettings::medium(),
            QualityTier::High => SsrSettings::high(),
            QualityTier::Ultra => SsrSettings::ultra(),
        };
        ssr_settings.enabled = true;
        let ssr_node = Arc::new(Mutex::new(None::<SsrPass>));
        let ssr_order = order_ssr.expect("SSR order buffer should exist when enabled");
        let mut ssr_builder = RenderPassBuilder::new("ssr")
            .read(hdr)
            .read(depth)
            .read_buffer(post_order)
            .write_buffer(ssr_order);
        if let Some(hiz_handle) = pipeline_resources.hiz_pyramid {
            ssr_builder = ssr_builder.read(hiz_handle);
        }
        let ssr_pass = ssr_builder.build();
        graph.add_render_pass(
            ssr_pass,
            make_node_callback(
                "ssr",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                ssr_node,
                move |ctx| SsrPass::new(ctx.device, scaled_width, scaled_height, &ssr_settings),
            ),
        );
        post_order = ssr_order;
    }

    // After the reflections, which only know the solid objects.
    let transparent_node = Arc::new(Mutex::new(None::<TransparentPass>));
    let transparent_pass = RenderPassBuilder::new("transparent")
        .add_color_attachment(hdr, None)
        .set_depth_attachment_desc(DepthAttachmentDesc::read_only(depth))
        .read(depth)
        .write(hdr)
        .read_buffer(post_order)
        .write_buffer(order_post)
        .build();
    graph.add_render_pass(
        transparent_pass,
        make_node_callback(
            "transparent",
            Arc::clone(&frame_resources),
            pipeline_resources.clone(),
            transparent_node,
            move |ctx| TransparentPass::new(ctx.device, ctx.queue, HDR_FORMAT, depth_format),
        ),
    );

    post_order = order_post;

    if let Some(motion) = motion_vectors.filter(|_| config.features.taa) {
        let order = graph.create_buffer("order_taa", BufferDesc::uniform(4));
        let node = Arc::new(Mutex::new(None::<TemporalPass>));
        graph.add_render_pass(
            RenderPassBuilder::new("taa")
                .read(hdr)
                .read(depth)
                .read(motion)
                .read_buffer(post_order)
                .write(hdr)
                .write_buffer(order)
                .build(),
            make_node_callback(
                "taa",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                node,
                move |ctx| TemporalPass::new(ctx.device, scaled_width, scaled_height),
            ),
        );
        post_order = order;
    }

    if config.features.auto_exposure {
        let order = graph.create_buffer("order_exposure", BufferDesc::uniform(4));
        let settings = config.output.auto_exposure;
        graph.add_render_pass(
            RenderPassBuilder::new("exposure")
                .read(hdr)
                .read_buffer(post_order)
                .write(hdr)
                .write_buffer(order)
                .build(),
            make_node_callback(
                "exposure",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                Arc::clone(&world.kept.exposure),
                move |ctx| ExposurePass::new(ctx.device, settings),
            ),
        );
        post_order = order;
    }

    let bloom_dependency = if config.features.bloom {
        let bloom_settings = BloomSettings::default();
        let bloom_node = Arc::new(Mutex::new(None::<BloomPass>));
        let bloom_tag = graph.create_texture("bloom_dependency", TextureDesc::hdr_target(1, 1));
        let bloom_pass = RenderPassBuilder::new("bloom")
            .read(hdr)
            .read_buffer(post_order)
            .write_buffer(order_bloom)
            .write(bloom_tag)
            .build();
        graph.add_render_pass(
            bloom_pass,
            make_node_callback(
                "bloom",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                bloom_node,
                move |ctx| BloomPass::new(ctx.device, scaled_width, scaled_height, &bloom_settings),
            ),
        );
        Some(bloom_tag)
    } else {
        None
    };

    let depth_debug_node = Arc::new(Mutex::new(None::<DepthDebugPass>));
    let depth_debug_pass = RenderPassBuilder::new("depth_debug")
        .add_color_attachment(hdr, Some([0.0, 0.0, 0.0, 1.0]))
        .read(depth)
        .build();
    graph.add_render_pass(
        depth_debug_pass,
        make_node_callback(
            "depth_debug",
            Arc::clone(&frame_resources),
            pipeline_resources.clone(),
            depth_debug_node,
            move |ctx| DepthDebugPass::new(ctx.device, HDR_FORMAT),
        ),
    );

    let hiz_debug_node = Arc::new(Mutex::new(None::<HizDebugPass>));
    let mut hiz_debug_builder = RenderPassBuilder::new("hiz_debug")
        .add_color_attachment(hdr, Some([0.0, 0.0, 0.0, 1.0]))
        .read(hdr);
    if let Some(hiz_handle) = pipeline_resources.hiz_pyramid {
        hiz_debug_builder = hiz_debug_builder.read(hiz_handle);
    }
    let hiz_debug_pass = hiz_debug_builder.build();
    graph.add_render_pass(
        hiz_debug_pass,
        make_node_callback(
            "hiz_debug",
            Arc::clone(&frame_resources),
            pipeline_resources.clone(),
            hiz_debug_node,
            move |ctx| HizDebugPass::new(ctx.device, HDR_FORMAT),
        ),
    );

    let shadow_debug_node = Arc::new(Mutex::new(None::<ShadowDebugPass>));
    let mut shadow_debug_builder = RenderPassBuilder::new("shadow_debug")
        .add_color_attachment(hdr, Some([0.0, 0.0, 0.0, 1.0]))
        .read(hdr)
        .read(depth);
    if let Some(order_shadow) = order_shadow {
        shadow_debug_builder = shadow_debug_builder.read_buffer(order_shadow);
    }
    let shadow_debug_pass = shadow_debug_builder.build();
    graph.add_render_pass(
        shadow_debug_pass,
        make_node_callback(
            "shadow_debug",
            Arc::clone(&frame_resources),
            pipeline_resources.clone(),
            shadow_debug_node,
            move |ctx| ShadowDebugPass::new(ctx.device, HDR_FORMAT),
        ),
    );

    let overdraw_debug_node = Arc::new(Mutex::new(None::<OverdrawDebugPass>));
    let overdraw_debug_pass = RenderPassBuilder::new("overdraw_debug")
        .add_color_attachment(hdr, Some([0.0, 0.0, 0.0, 1.0]))
        .read(hdr)
        .read(depth)
        .build();
    graph.add_render_pass(
        overdraw_debug_pass,
        make_node_callback(
            "overdraw_debug",
            Arc::clone(&frame_resources),
            pipeline_resources.clone(),
            overdraw_debug_node,
            move |ctx| OverdrawDebugPass::new(ctx.device, HDR_FORMAT, depth_format),
        ),
    );

    let tonemap_node = Arc::new(Mutex::new(None::<TonemapPass>));
    let tonemap_output = ldr_output.unwrap_or(output);
    let mut tonemap_builder = RenderPassBuilder::new("tonemap")
        .add_color_attachment(tonemap_output, None)
        .read(hdr)
        .write(tonemap_output);
    tonemap_builder = if config.features.bloom {
        tonemap_builder.read_buffer(order_bloom)
    } else {
        tonemap_builder.read_buffer(post_order)
    };
    if let Some(bloom_tag) = bloom_dependency {
        tonemap_builder = tonemap_builder.read(bloom_tag);
    }
    let tonemap_pass = tonemap_builder.build();
    graph.add_render_pass(
        tonemap_pass,
        make_node_callback(
            "tonemap",
            Arc::clone(&frame_resources),
            pipeline_resources.clone(),
            tonemap_node,
            move |ctx| {
                TonemapPass::with_size(
                    ctx.device,
                    ctx.queue,
                    surface_format,
                    scaled_width,
                    scaled_height,
                )
            },
        ),
    );

    // Anti-aliasing reads the tone mapped image, so it has to come last.
    if let Some(ldr_handle) = ldr_output {
        let aa_node = Arc::new(Mutex::new(None::<AAPass>));
        graph.add_render_pass(
            RenderPassBuilder::new("aa")
                .read(ldr_handle)
                .write(output)
                .build(),
            make_node_callback(
                "aa",
                Arc::clone(&frame_resources),
                pipeline_resources.clone(),
                aa_node,
                move |ctx| {
                    AAPass::new(
                        ctx.device,
                        scaled_width,
                        scaled_height,
                        surface_format,
                        aa_mode,
                    )
                },
            ),
        );
    }

    let compiled = graph
        .compile()
        .map_err(|err| PipelineBuildError::GraphCompileFailed(err.to_string()))?;

    Ok(CompiledPipeline {
        graph: compiled,
        resources: pipeline_resources,
        frame_resources,
    })
}

fn make_node_callback<N, F>(
    pass_name: &'static str,
    frame_resources: Arc<Mutex<PassResources>>,
    handles: PipelineResources,
    node: Arc<Mutex<Option<N>>>,
    init: F,
) -> crate::graph::RenderPassCallback
where
    N: Node + 'static,
    F: for<'a> Fn(&RenderPassExecutionContext<'a>) -> N + Send + Sync + 'static,
{
    Box::new(move |ctx| {
        let mut resources = frame_resources
            .lock()
            .expect("graph frame resources lock poisoned");
        update_pass_resources(&mut resources, ctx, &handles, pass_name);

        let mut node_guard = node.lock().expect("graph pass lock poisoned");
        if node_guard.is_none() {
            *node_guard = Some(init(ctx));
        }

        let node_ref = node_guard
            .as_mut()
            .expect("graph pass should be initialized");

        if validation_enabled() && node_ref.is_enabled() {
            if let Err(err) = validate_pass_inputs(pass_name, node_ref, &resources) {
                log::error!("{}", err);
                debug_assert!(false, "{err}");
                return;
            }
        }

        let mut node_ctx = NodeContext {
            device: ctx.device,
            queue: ctx.queue,
            encoder: ctx.encoder,
            frame_index: resources.frame_index,
            delta_time: resources.delta_time,
            surface_format: resources.surface_format,
        };

        node_ref.on_settings_changed(&resources.settings);

        if let Err(err) = node_ref.run(&mut node_ctx, &resources) {
            log::warn!("Render graph pass '{}' failed: {}", pass_name, err);
        }
    })
}

fn update_pass_resources(
    pass_resources: &mut PassResources,
    ctx: &RenderPassExecutionContext<'_>,
    handles: &PipelineResources,
    pass_name: &'static str,
) {
    let ldr_view = handles
        .ldr_output
        .and_then(|handle| ctx.get_texture_resource(handle))
        .map(|resource| Arc::clone(&resource.view));
    if let Some(view) = ldr_view.as_ref() {
        pass_resources.add_texture(resources::LDR_OUTPUT, Arc::clone(view));
    }

    if let Some(view) = ctx
        .get_texture_resource(handles.output)
        .map(|resource| Arc::clone(&resource.view))
    {
        let use_ldr_surface = pass_name == "tonemap" && ldr_view.is_some();
        if use_ldr_surface {
            if let Some(view) = ldr_view.as_ref() {
                pass_resources.set_surface_view(Arc::clone(view));
            }
        } else {
            pass_resources.set_surface_view(Arc::clone(&view));
        }
    } else {
        log::warn!("Render graph pass '{}' missing output view", pass_name);
    }

    if let Some(view) = ctx
        .get_texture_resource(handles.hdr)
        .map(|resource| Arc::clone(&resource.view))
    {
        pass_resources.set_hdr_view(Arc::clone(&view));
        pass_resources.add_texture(resources::HDR_COLOR, Arc::clone(&view));
    } else {
        log::warn!("Render graph pass '{}' missing HDR view", pass_name);
    }

    if let Some(view) = ctx
        .get_texture_resource(handles.depth)
        .map(|resource| Arc::clone(&resource.view))
    {
        pass_resources.set_depth_view(Arc::clone(&view));
        pass_resources.add_texture(resources::DEPTH, Arc::clone(&view));
    } else {
        log::warn!("Render graph pass '{}' missing depth view", pass_name);
    }

    if let Some(handle) = handles.hiz_pyramid {
        if let Some(view) = ctx
            .get_texture_resource(handle)
            .map(|resource| Arc::clone(&resource.view))
        {
            pass_resources.add_texture(resources::HIZ_PYRAMID, Arc::clone(&view));
        }
    }

    if let Some(handle) = handles.motion_vectors {
        if let Some(view) = ctx
            .get_texture_resource(handle)
            .map(|resource| Arc::clone(&resource.view))
        {
            pass_resources.add_texture(resources::MOTION_VECTORS, Arc::clone(&view));
        }
    }

    if let Some(handle) = handles.normals {
        if let Some(view) = ctx
            .get_texture_resource(handle)
            .map(|resource| Arc::clone(&resource.view))
        {
            pass_resources.add_texture(resources::NORMALS, Arc::clone(&view));
        }
    }

    if let Some(handle) = handles.roughness {
        if let Some(view) = ctx
            .get_texture_resource(handle)
            .map(|resource| Arc::clone(&resource.view))
        {
            pass_resources.add_texture(resources::ROUGHNESS, Arc::clone(&view));
        }
    }
}

fn validate_pass_inputs(
    pass_name: &str,
    node: &dyn Node,
    resources: &PassResources,
) -> Result<(), NodeError> {
    let missing: Vec<&'static str> = node
        .inputs()
        .into_iter()
        .filter(|name| !resource_present(resources, name))
        .collect();

    if missing.is_empty() {
        return Ok(());
    }

    let missing_list = missing.join(", ");
    Err(NodeError::MissingResource(format!(
        "pass '{pass_name}' missing inputs: {missing_list}"
    )))
}

fn resource_present(resources: &PassResources, name: &str) -> bool {
    resources.get_texture(name).is_some() || resources.get_buffer(name).is_some()
}

fn validation_enabled() -> bool {
    if !cfg!(debug_assertions) {
        return false;
    }

    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("VIBE_VALIDATE_PASSES").is_some())
}

fn hiz_mip_count(width: u32, height: u32) -> u32 {
    let max_dim = width.max(height).max(1);
    (max_dim as f32).log2().floor() as u32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_plus_builder_compiles_minimal_graph() {
        let config = RenderPipelineConfig::default();
        let world = RenderWorldData {
            frame_index: 0,
            target_size: (1280, 720),
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
            ..Default::default()
        };

        let pipeline = build_forward_plus_pipeline(&config, &world).expect("pipeline builds");

        assert_eq!(pipeline.graph.pass_count(), 9);
        assert_ne!(pipeline.resources.output, pipeline.resources.hdr);
        assert!(pipeline.resources.motion_vectors.is_none());
        assert!(pipeline.resources.history.is_empty());
    }

    #[test]
    fn anti_aliasing_pass_exists_only_when_enabled() {
        let world = RenderWorldData {
            frame_index: 0,
            target_size: (1280, 720),
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
            ..Default::default()
        };
        let mut config = RenderPipelineConfig::default();
        let without = build_forward_plus_pipeline(&config, &world).expect("pipeline builds");
        config.features.fxaa = true;
        let with = build_forward_plus_pipeline(&config, &world).expect("pipeline builds");

        assert_eq!(with.graph.pass_count(), without.graph.pass_count() + 1);
        assert!(without.resources.ldr_output.is_none());
        assert!(with.resources.ldr_output.is_some());
    }

    #[test]
    fn forward_plus_builder_allocates_temporal_resources() {
        let mut config = RenderPipelineConfig::default();
        config.temporal.enabled = true;
        config.temporal.history_length = 3;
        let world = RenderWorldData {
            frame_index: 0,
            target_size: (1280, 720),
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
            ..Default::default()
        };

        let pipeline = build_forward_plus_pipeline(&config, &world).expect("pipeline builds");
        assert!(pipeline.resources.motion_vectors.is_some());
        assert_eq!(pipeline.resources.history.len(), 3);
    }

    #[test]
    fn validate_pass_inputs_reports_missing() {
        struct TestNode;

        impl Node for TestNode {
            fn name(&self) -> &str {
                "test"
            }

            fn run(
                &self,
                _ctx: &mut NodeContext<'_>,
                _resources: &PassResources,
            ) -> Result<(), NodeError> {
                Ok(())
            }

            fn inputs(&self) -> Vec<&'static str> {
                vec![resources::DEPTH, resources::CAMERA]
            }
        }

        let resources = PassResources::default();
        let error = validate_pass_inputs("test", &TestNode, &resources)
            .expect_err("expected missing resource error");

        assert!(matches!(error, NodeError::MissingResource(_)));
    }
}
