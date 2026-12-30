//! High-level render pass implementations for the Vibe renderer.
//!
//! This module provides reusable, self-contained render pass implementations
//! that can be composed to build rendering pipelines. Each pass implements
//! the [`Node`] trait, allowing them to be added to a render graph.
//!
//! # Architecture
//!
//! The pass system is built on top of the low-level [`graph`](crate::graph) module:
//!
//! - **Node trait**: Defines the interface for render passes
//! - **Pass implementations**: Self-contained passes (Shadow, Opaque, etc.)
//!
//! # Available Passes
//!
//! | Pass | Description |
//! |------|-------------|
//! | [`ShadowPass`] | Shadow map rendering (single + CSM) |
//! | [`SkyboxPass`] | The sky, computed or from an HDR picture |
//! | [`OpaquePass`] | PBR forward rendering for opaque geometry |
//! | [`TransparentPass`] | Sorted transparent geometry |
//! | [`SpritePass`] | Sprites in the world |
//! | [`WorldTextPass`] | Text in the world |
//! | [`BloomPass`] | Bloom extraction and blur |
//! | [`TonemapPass`] | HDR to SDR conversion |
//! | [`TemporalPass`] | Temporal anti-aliasing (TAA), before bloom and tone mapping |
//! | [`AAPass`] | FXAA in the finished picture, and the way to the surface |
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::pass::{Node, NodeContext, NodeError, PassResources};
//!
//! struct CustomPass;
//!
//! impl Node for CustomPass {
//!     fn name(&self) -> &str {
//!         "custom"
//!     }
//!
//!     fn run(&self, _ctx: &mut NodeContext<'_>, _resources: &PassResources) -> Result<(), NodeError> {
//!         Ok(())
//!     }
//! }
//! ```
//!
//! # Design Goals
//!
//! - **Modularity**: Each pass is self-contained with its own resources
//! - **Configurability**: Passes can be added, removed, or reordered
//! - **Reusability**: Standard passes work out of the box
//! - **Extensibility**: Users can implement custom passes via the Node trait

mod frame_buffers;
mod frame_settings;
mod kept_bind_groups;
pub(crate) mod kept_uniform;
mod node;
mod outputs;
mod surface_inputs;
mod targets;

// Pass implementations
mod aa_pass;
mod air_volume_pass;
mod bloom_pass;
mod depth_debug_pass;
mod depth_prepass;
mod even_light;
mod exposure_pass;
mod gbuffer_pass;
mod hiz_debug_pass;
mod indirect_light_pass;
mod lens_pass;
mod lit_air_pass;
mod local_exposure_pass;
mod local_shadow_pass;
pub(crate) mod material_debug;
mod motion_vectors_pass;
mod opaque_pass;
mod open_sky_pass;
mod overdraw_debug_pass;
mod reflection_probe_pass;
mod scale_pass;
mod shadow_debug_pass;
mod shadow_pass;
mod skybox_pass;
mod sprite_pass;
mod ssao_pass;
mod ssr_pass;
mod temporal_pass;
mod tonemap_pass;
mod transparent_pass;
mod volume_light_pass;
mod world_text_pass;

pub(crate) use kept_bind_groups::KeptBindGroups;
pub(crate) use kept_uniform::KeptUniform;
// Re-export the Node trait and related types
pub use even_light::EvenLight;
pub use frame_buffers::{SceneBuffers, ViewBuffers};
pub use frame_settings::FrameSettings;
pub use node::{LightBuffers, Node, NodeContext, NodeError, NodeId, PassResources, SceneLight};
pub use outputs::PassOutputs;
pub(crate) use surface_inputs::{surface_groups, SurfaceLayouts, SurfaceSamplers};
pub use targets::TargetViews;

// Re-export pass implementations
pub use aa_pass::{AAMode, AAPass};
pub use air_volume_pass::AirVolumePass;
pub use bloom_pass::BloomPass;
pub use depth_debug_pass::DepthDebugPass;
pub use depth_prepass::{DepthPrepass, DEPTH_PREPASS_FORMAT};
pub use exposure_pass::ExposurePass;
pub(crate) use exposure_pass::{create_exposure_buffer, NO_EXPOSURE};
pub use gbuffer_pass::{
    GBufferPass, SurfaceParts, GBUFFER_DEPTH_FORMAT, NORMALS_FORMAT, ROUGHNESS_FORMAT,
};
pub use hiz_debug_pass::HizDebugPass;
pub use indirect_light_pass::IndirectLightPass;
pub use lens_pass::LensPass;
pub(crate) use lens_pass::{LensTextures, TILE as LENS_TILE};
pub use lit_air_pass::{LitAirOutput, LitAirPass, LitAirReads};
pub use local_exposure_pass::LocalExposurePass;
pub use local_shadow_pass::LocalShadowPass;
pub use motion_vectors_pass::{MotionVectorsPass, MotionVectorsUniform, MOTION_VECTORS_FORMAT};
pub use opaque_pass::{OpaquePass, HDR_FORMAT};
pub use open_sky_pass::{OpenSkyOutput, OpenSkyPass};
pub use overdraw_debug_pass::OverdrawDebugPass;
pub use reflection_probe_pass::ReflectionProbePass;
pub use scale_pass::{Framed, ScalePass};
pub use shadow_debug_pass::ShadowDebugPass;
pub use shadow_pass::ShadowPass;
pub use skybox_pass::SkyboxPass;
pub(crate) use sprite_pass::{GlowSettings, SpriteGlow, SpriteGroups, WideViews};
pub use sprite_pass::{SpritePass, SpriteSettings};
pub use ssao_pass::SsaoPass;
pub use ssr_pass::SsrPass;
pub use temporal_pass::TemporalPass;
pub use tonemap_pass::TonemapPass;
pub use transparent_pass::TransparentPass;
pub use volume_light_pass::VolumeLightPass;
pub use world_text_pass::{WorldTextPass, WorldTextSettings};

/// A device for a unit test, or `None` without a GPU, unless `VIBE_REQUIRE_GPU` is set.
#[cfg(test)]
pub(crate) fn test_device() -> Option<wgpu::Device> {
    test_context().map(|context| context.device)
}

/// The same with its queue, for a test that reads what the GPU has made.
#[cfg(test)]
pub(crate) fn test_context() -> Option<crate::RenderContext> {
    crate::test_gpu::keep_driver_loaded();
    match pollster::block_on(crate::RenderContext::new_headless(8, 8)) {
        Ok(context) => Some(context),
        Err(err) => {
            assert!(
                std::env::var_os("VIBE_REQUIRE_GPU").is_none(),
                "no GPU adapter: {err}"
            );
            eprintln!("skipped: {err}");
            None
        }
    }
}
