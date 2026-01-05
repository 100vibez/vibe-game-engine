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

// Graphics/rendering code commonly uses these patterns that clippy warns about
#![allow(
    clippy::cast_precision_loss,            // u32/i32 -> f32 is standard in graphics
    clippy::cast_possible_truncation,       // f64 -> f32 is intentional
    clippy::cast_sign_loss,                 // signed to unsigned for indices
    clippy::similar_names,                  // x, y, z, w, u, v are fine
    clippy::many_single_char_names,         // math variables
    clippy::too_many_arguments,             // GPU pipeline setup often needs many params
    clippy::unreadable_literal,             // hex colors and magic numbers
    clippy::doc_markdown,                   // wgpu, WebGPU, etc. don't need backticks
    clippy::float_cmp,                      // comparing to 0.0, 1.0 is intentional in graphics
    clippy::redundant_closure,              // closures improve readability for map operations
    clippy::redundant_closure_for_method_calls,
    clippy::uninlined_format_args,          // format!("{}", x) is clearer than format!("{x}")
    clippy::needless_pass_by_value,         // trait impls often require pass by value
    clippy::too_many_lines,                 // rendering functions are complex
    clippy::missing_panics_doc,             // internal panics are documented via expect()
    clippy::struct_excessive_bools,         // pipeline state flags
    clippy::field_reassign_with_default,    // builder-style initialization
    clippy::missing_errors_doc,             // error types are self-explanatory
    clippy::must_use_candidate              // not all returns need #[must_use]
)]

// Module declarations
mod bloom;
mod brdf_lut;
mod camera;
pub mod contact_shadows;
mod context;
pub mod culling;
mod error;
pub mod fog;
mod fxaa;
pub mod graph;
mod hdr_target;
mod irradiance;
mod light;
mod light_uniform;
mod pbr_pipeline;
mod pipeline;
mod plugin;
mod prefilter;
mod render_world;
pub mod scene;
mod ssao;
mod ssr;
mod taa;
mod tonemapping;

pub mod post_process;

pub mod material;
pub mod mesh;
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
pub use error::RenderError;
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
pub use irradiance::{IrradianceMap, DEFAULT_IRRADIANCE_MAP_SIZE};
pub use pbr_pipeline::{
    CameraUniformPbr, IndirectDrawCommand, ModelUniformPbr, PbrIndirectPipeline, PbrPipeline,
    ShadowDataUniform, PBR_FORWARD_SHADER, PBR_INDIRECT_SHADER,
};
pub use pipeline::{TexturedPipeline, UnlitPipeline};
pub use prefilter::{
    PrefilterMap, DEFAULT_PREFILTER_MIP_LEVELS, DEFAULT_PREFILTER_SAMPLE_COUNT,
    DEFAULT_PREFILTER_SIZE,
};
pub use texture_utils::{
    create_default_metallic_roughness_texture, create_default_normal_texture,
    create_material_sampler, create_solid_color_texture, DefaultTextures,
};

// HDR and post-processing exports
pub use hdr_target::{HdrRenderTarget, HDR_DEPTH_FORMAT, HDR_NORMAL_FORMAT, HDR_TEXTURE_FORMAT};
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

// SSAO exports
pub use ssao::{
    generate_hemisphere_samples, SsaoCameraUniform, SsaoParams, SsaoPipeline, SsaoSettings,
    DEFAULT_BLUR_RADIUS, DEFAULT_SSAO_BIAS, DEFAULT_SSAO_INTENSITY, DEFAULT_SSAO_RADIUS,
    DEFAULT_SSAO_SAMPLE_COUNT, MAX_SSAO_SAMPLES, NOISE_TEXTURE_SIZE,
};

// SSR (Screen-Space Reflections) exports
pub use ssr::{
    SsrCameraUniform, SsrCompositeParams, SsrCompositePipeline, SsrParams, SsrPipeline,
    SsrSettings, DEFAULT_BINARY_SEARCH_STEPS, DEFAULT_DISTANCE_FADE_END,
    DEFAULT_DISTANCE_FADE_START, DEFAULT_EDGE_FADE_END, DEFAULT_EDGE_FADE_START, DEFAULT_INTENSITY,
    DEFAULT_MAX_DISTANCE, DEFAULT_MAX_STEPS, DEFAULT_RAY_BIAS, DEFAULT_STRIDE,
    DEFAULT_STRIDE_MULTIPLIER, DEFAULT_THICKNESS, SSR_COMPOSITE_SHADER, SSR_OUTPUT_FORMAT,
    SSR_SHADER,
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
