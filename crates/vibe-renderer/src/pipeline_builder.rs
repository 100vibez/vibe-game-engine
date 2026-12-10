//! Render graph pipeline builder interfaces.
//!
//! The pipeline builder translates a validated configuration into a render graph
//! definition and compiles it into an executable graph.
//!
//! The frame is put together by one function for each pass. `PASSES` holds their order.

use std::sync::{Arc, Mutex};

use thiserror::Error;

use crate::graph::{CompiledGraph, TextureHandle};
use crate::kept_passes::KeptPasses;
use crate::pass::PassResources;
use crate::pipeline_config::{ConfigError, RenderPipelineConfig};

mod compute;
mod debug;
mod frame;
mod node;
mod post;
mod scene;

use frame::Frame;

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
    pub resources: FrameTargets,
    pub frame_resources: Arc<Mutex<PassResources>>,
}

/// The textures of the frame that the graph makes, as handles of the graph.
///
/// The builder makes them when the frame is put together. Before each pass, the graph gives the
/// pass their views as `TargetViews`.
#[derive(Debug, Clone)]
pub struct FrameTargets {
    pub output: TextureHandle,
    pub hdr: TextureHandle,
    /// Light at the size of the display, after temporal anti-aliasing. The same handle as
    /// `hdr` when the render size is the size of the display.
    pub display_hdr: TextureHandle,
    pub depth: TextureHandle,
    pub hiz_pyramid: Option<TextureHandle>,
    pub motion_vectors: Option<TextureHandle>,
    pub ldr_output: Option<TextureHandle>,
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

/// The passes of the frame, in the order in which they are added to the graph.
///
/// Each function adds its pass, or nothing if the configuration does not ask for it.
const PASSES: [fn(&mut Frame<'_>); 22] = [
    scene::shadows,
    scene::local_shadows,
    scene::indirect_light,
    scene::depth,
    compute::motion_vectors,
    compute::hiz,
    scene::ssao,
    scene::skybox,
    scene::opaque,
    scene::ssr,
    scene::transparent,
    post::taa,
    post::scale,
    post::exposure,
    post::bloom,
    debug::depth_debug,
    debug::hiz_debug,
    debug::shadow_debug,
    debug::overdraw_debug,
    debug::scale,
    post::tonemap,
    post::anti_aliasing,
];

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

    let mut frame = Frame::new(config, world);
    for add_pass in PASSES {
        add_pass(&mut frame);
    }
    frame.finish()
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
    fn temporal_anti_aliasing_gets_motion_vectors() {
        let mut config = RenderPipelineConfig::default();
        config.features.taa = true;
        let world = RenderWorldData {
            frame_index: 0,
            target_size: (1280, 720),
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
            ..Default::default()
        };

        let pipeline = build_forward_plus_pipeline(&config, &world).expect("pipeline builds");
        assert!(pipeline.resources.motion_vectors.is_some());
    }
}
