// Allow dead code during renderer development - some fields are reserved for upcoming features
#![allow(dead_code)]

//! WebGPU-based 3D rendering for Vibe.
//!
//! This crate provides rendering capabilities including:
//! - WebGPU initialization and management
//! - Camera and viewport handling
//! - Mesh and material systems
//! - Forward rendering pipeline
//! - Shader compilation and management
//!
//! # High-Level API
//!
//! For most users, the high-level types are recommended:
//! - [`RenderWorld`] - Manages GPU resources with opaque handles
//! - [`MeshHandle`] / [`TextureHandle`] - Opaque resource references
//! - [`Renderable`] - Marks entities for automatic rendering
//!
//! # Low-Level API
//!
//! For advanced use cases, direct wgpu access is available through:
//! - [`RenderContext`] - Direct wgpu state access

// Module declarations
mod blit;
mod bloom;
mod brdf_lut;
mod camera;
pub mod contact_shadows;
mod context;
pub mod csm;
pub mod culling;
pub mod depth_prepass;
mod error;
pub mod fog;
mod fxaa;
pub mod graph;
mod hdr_target;
pub mod ibl;
mod irradiance;
mod light;
mod light_uniform;
pub mod local_shadows;
pub mod pass;
mod pbr;
mod pipeline;
mod pipeline_builder;
mod pipeline_config;
mod plugin;
mod prefilter;
mod render_world;
pub mod scene;
mod ssao;
pub mod ssr;
mod taa;
mod tonemapping;

pub mod post_process;

pub mod material;
pub mod mesh;
mod mesh_shapes;
pub mod settings;
pub mod shader;
pub mod shadow;
pub mod skybox;
pub mod systems;
pub mod texture_utils;
pub mod vertex;

// High-level exports (recommended)
pub use render_world::{MeshHandle, RenderWorld, Renderable, TextureHandle};

// Component/resource exports
pub use camera::{Camera, CameraUniform, Projection};
pub use error::{RenderError, SurfaceError};
pub use light::{AmbientLight, DirectionalLight, PointLight, SpotLight};
pub use light_uniform::{
    DirectionalLightUniform, LightingUniform, PointLightUniform, SpotLightUniform,
    MAX_DIRECTIONAL_LIGHTS, MAX_POINT_LIGHTS, MAX_SPOT_LIGHTS,
};
pub use material::{Material, MaterialTextures, ModelUniform, TextureFlags, UnlitModelUniform};
pub use mesh::{GpuMesh, Mesh, MeshData, MeshSource, PrimitiveType};
pub use plugin::RenderPlugin;
pub use settings::{
    AntiAliasingMode, QualityLevel, QualityPreset, RenderSettings, ShadowSettings, Tonemapping,
    VsyncMode,
};
pub use shadow::{
    calculate_light_view_proj, create_shadow_map, create_shadow_sampler, FrustumCorners,
    PcfQuality, ShadowLightUniform, ShadowMap, ShadowMapArray, ShadowModelUniform,
    ShadowPassDescriptor, ShadowPipeline, DEFAULT_SHADOW_MAP_SIZE,
};
pub use skybox::{
    create_cube_map_from_faces, create_cube_map_texture, create_default_cube_map, CubeMapTexture,
    CubeMapTextureHandle, Skybox, SkyboxPipeline, SkyboxUniform, SKYBOX_SHADER,
};
pub use vertex::Vertex;

// Low-level exports (for advanced use)
pub use bloom::{BloomPipeline, BloomSettings, BLOOM_SHADER, DEFAULT_BLOOM_MIP_LEVELS};
pub use brdf_lut::{BrdfLut, DEFAULT_BRDF_LUT_SIZE, DEFAULT_SAMPLE_COUNT};
pub use context::RenderContext;
pub use fxaa::{FxaaParams, FxaaPipeline, FxaaQuality, FxaaSettings, FXAA_SHADER};
pub use ibl::IblManager;
pub use irradiance::{IrradianceMap, DEFAULT_IRRADIANCE_MAP_SIZE};
pub use pbr::{
    create_material_texture_bind_group, create_material_texture_bind_group_layout,
    CameraUniformPbr, IndirectDrawCommand, MaterialTextureViews, ModelUniformPbr,
    PbrIndirectPipeline, PbrPipeline, ShadowDataUniform, PBR_FORWARD_SHADER, PBR_INDIRECT_SHADER,
};
pub use pipeline::{TexturedPipeline, UnlitPipeline};
pub use pipeline_builder::{
    CompiledPipeline, ForwardPlusBuilder, PipelineBuildError, PipelineBuilder, PipelineResources,
    RenderWorldData,
};
pub use pipeline_config::{
    ConfigError, FeatureToggles, OutputSettings, PipelineTemplate, QualitySettings, QualityTier,
    RenderPipelineConfig, TemporalSettings,
};
pub use prefilter::{
    PrefilterMap, DEFAULT_PREFILTER_MIP_LEVELS, DEFAULT_PREFILTER_SAMPLE_COUNT,
    DEFAULT_PREFILTER_SIZE,
};
pub use texture_utils::{
    create_default_metallic_roughness_texture, create_default_normal_texture,
    create_material_sampler, create_solid_color_texture, DefaultTextures,
};

// HDR and post-processing exports
pub use blit::{BlitParams, BlitPipeline, BLIT_SHADER};
pub use hdr_target::{HdrRenderTarget, HDR_DEPTH_FORMAT, HDR_TEXTURE_FORMAT};
pub use post_process::{PostProcessPipeline, PostProcessSettings};
pub use tonemapping::{
    ToneMappingMode, ToneMappingPipeline, ToneMappingUniform, TONEMAPPING_SHADER,
};

// TAA (Temporal Anti-Aliasing) exports
pub use taa::{
    apply_jitter_to_projection,
    get_jitter_offset,
    halton,
    // AAA-style texture formats
    texture_formats,
    TaaCameraUniform,
    TaaParams,
    TaaPipeline,
    TaaSettings,
    DEFAULT_CLIP_K,
    DEFAULT_CLIP_K_HIST,
    DEFAULT_DEPTH_REJECT_ABS,
    DEFAULT_DEPTH_REJECT_REL,
    // Legacy constants
    DEFAULT_FEEDBACK_FACTOR,
    DEFAULT_FEEDBACK_MAX,
    DEFAULT_FEEDBACK_MIN,
    // AAA-style TAA constants
    DEFAULT_JITTER_SAMPLES,
    DEFAULT_LUMA_DIFF_SCALE,
    DEFAULT_MOTION_SENSITIVITY,
    DEFAULT_NORMAL_DOT_MIN,
    DEFAULT_REACTIVE_SCALE,
    DEFAULT_VARIANCE_GAMMA,
    TAA_SHADER,
};

// Depth prepass and HiZ exports
pub use depth_prepass::{
    HizParams, HizPyramid, HizPyramidPipeline, HIZ_FORMAT, HIZ_WORKGROUP_SIZE,
};

// Cascaded Shadow Maps exports
pub use csm::{
    CascadeData, CascadeSplits, CsmConfig, CsmParams, CsmUniform, DEFAULT_CASCADE_DISTANCES,
    DEFAULT_CASCADE_RESOLUTION, DEFAULT_CSM_ATLAS_SIZE, MAX_CASCADES,
};

// SSAO exports
pub use ssao::{
    generate_hemisphere_samples, SsaoCameraUniform, SsaoParams, SsaoPipeline, SsaoSettings,
    DEFAULT_BLUR_RADIUS, DEFAULT_SSAO_BIAS, DEFAULT_SSAO_INTENSITY, DEFAULT_SSAO_RADIUS,
    DEFAULT_SSAO_SAMPLE_COUNT, MAX_SSAO_SAMPLES, NOISE_TEXTURE_SIZE,
};

// Contact shadows exports
pub use contact_shadows::{ContactShadowSettings, ContactShadowUniform};

// Fog exports
pub use fog::{
    create_fog_bind_group, create_fog_bind_group_layout, FogMode, FogSettings, FogUniform,
};

// GPU Culling exports
pub use culling::{
    CullUniforms, CullingConfig, DrawIndexedIndirect, Frustum, FrustumPlane, FrustumPlaneIndex,
    GpuCullingPipeline, MeshDescriptor, ObjectData, DEFAULT_MAX_MESHES, DEFAULT_MAX_OBJECTS,
    GPU_CULL_SHADER, WORKGROUP_SIZE,
};

// Screen-Space Reflections exports
pub use ssr::{
    SsrCameraParams, SsrParams, SsrPipeline, SsrResolvePipeline, SsrSettings,
    DEFAULT_SSR_MAX_DISTANCE, DEFAULT_SSR_MAX_STEPS, DEFAULT_SSR_REFINEMENT_STEPS,
    DEFAULT_SSR_THICKNESS, SSR_WORKGROUP_SIZE,
};

// Render Pass exports (Node-based architecture)
pub use pass::{
    resources, AAMode, AAPass, BloomPass, DepthPrepass, DrawCall, Node, NodeContext, NodeError,
    NodeId, OpaquePass, PassResources, ShadowDebugPass, ShadowPass, SkyboxPass, SsaoPass, SsrPass,
    TonemapPass, TransparentPass, DEPTH_PREPASS_FORMAT, HDR_FORMAT,
};

/// Version information for the renderer crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Placeholder struct to ensure the crate compiles.
pub struct Renderer;

impl Renderer {
    /// Creates a new renderer instance.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}
