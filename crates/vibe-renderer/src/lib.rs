//! WebGPU-based 3D rendering for Vibe.
//!
//! This crate provides rendering capabilities including:
//! - WebGPU initialization and management
//! - Camera and viewport handling
//! - Mesh and material systems
//! - Deferred and forward shading of surfaces, chosen by [`RenderConfig`]
//! - Shadows, indirect light, reflections and post-processing
//! - Shader compilation and management
//!
//! # Low-Level API
//!
//! For advanced use cases, direct wgpu access is available through:
//! - [`RenderContext`] - Direct wgpu state access

// Module declarations
#[macro_use]
pub mod shader_files;
mod air_volume;
mod backends;
mod blit;
mod bloom;
mod body_shade;
mod brdf_lut;
mod camera;
mod camera_view;
pub mod contact_shadows;
mod context;
pub mod csm;
pub mod culling;
pub mod depth_prepass;
mod error;
mod feature;
mod film;
mod fixed_view;
pub mod fog;
mod fxaa;
mod game_feature;
pub mod gi;
mod grading;
pub mod graph;
mod ground_layers;
mod hdr_target;
mod kept_buffer;
mod lens;
mod light;
mod light_clusters;
mod light_uniform;
mod lit_air;
mod local_exposure;
pub mod local_shadows;
mod look;
pub mod pass;
mod pbr;
mod pipeline;
mod pipeline_builder;
mod pipeline_config;
mod pixel_art;
pub mod rays;
pub mod reflection_probes;
mod render_choices;
mod report;
mod rounding;
mod slots;
mod ssao;
pub mod ssr;
mod stored;
mod taa;
#[cfg(test)]
mod test_gpu;
mod tonemapping;

pub mod boxes;
pub mod material;
pub mod mesh;
mod mesh_shapes;
mod object_depth;
pub mod objects;
pub mod pixel_layer;
pub mod shader;
pub mod shadow;
pub mod sky;
pub mod sky_openness;
pub mod sprite;
pub mod text;
pub mod texture_utils;
pub mod timing;
mod tint;
pub mod vertex;
pub mod work;

// High-level exports (recommended)

// Component/resource exports
pub use camera::{Camera, CameraExposure, CameraUniform, Projection};
pub use camera_view::{CameraView, Ray};
pub use error::{RenderError, SurfaceError};
pub use feature::{Reads, RenderFeature};
pub use fixed_view::FixedView;
pub use game_feature::{Added, GameFeature, Point};
pub use gi::{ProbeVolume, SceneBouncedLight, VolumePlace};
pub use light::{AmbientLight, DirectionalLight, PointLight, SpotLight};
pub use light_clusters::{ClusterUniform, LightClusters};
pub use light_uniform::{
    DirectionalLightUniform, LampUniform, Lighting, LightingUniform, MAX_DIRECTIONAL_LIGHTS,
};
pub use local_exposure::LocalExposureSettings;
pub use material::{
    Material, MaterialTextures, ModelUniform, TextureFlags, TextureMapping, UnlitModelUniform,
};
pub use mesh::{
    GpuMesh, Mesh, MeshChunk, MeshData, MeshShadow, MeshSource, PrimitiveType, SecondCoordinates,
};
pub use object_depth::{ObjectDepth, OBJECT_DEPTH_FORMAT};
pub use pixel_art::PixelArtView;
mod water;
pub use look::{
    rows_in_effect, rows_left_out, BandEdge, LookAir, LookNames, LookRows, LookUniform,
    SurfaceLook, SurfaceLooks, MAX_LOOKS,
};
pub use water::{DepthOfWater, LevelWater, WaterBody, WaterDepth, WaterWind};

pub use reflection_probes::{ProbePlace, ProbeScene, ReflectionProbe};
pub use shadow::{ShadowPipeline, SHADOW_DEPTH_FORMAT};
pub use sky::{
    AirSource, PictureLight, PictureSun, SkyMaps, SkyPicture, SkySource, SkySun, Skybox,
    SkyboxUniform,
};
pub use vertex::Vertex;

// Low-level exports (for advanced use)
pub use air_volume::AirVolumeSettings;
pub use backends::SUPPORTED_BACKENDS_NOTE;
pub use bloom::{BloomPipeline, BloomSettings, SceneBloom, BLOOM_SHADER, GLOW_LISTS};
pub use brdf_lut::{BrdfLut, DEFAULT_BRDF_LUT_SIZE, DEFAULT_SAMPLE_COUNT};
pub use context::RenderContext;
pub use film::{FilmFrame, FilmParts, SceneFilm, SceneSharpening};
pub use fxaa::{FxaaParams, FxaaPipeline, FxaaQuality, FxaaSettings, FXAA_SHADER};
pub use grading::{SceneGrade, SceneToneCurve};
pub use ground_layers::{GroundGroup, GroundSet, MeshGround, SetLayer};
pub use lens::{LensBlur, LensSettings};
pub use pbr::{
    create_material_texture_bind_group, create_material_texture_bind_group_layout,
    CameraUniformPbr, MaterialTextureViews, ModelUniformPbr, PbrPipeline, SampledView,
    SurfaceEntry, SurfaceShader,
};
pub use pipeline::UnlitPipeline;
pub use pipeline_builder::{
    CompiledPipeline, ForwardPlusBuilder, FrameBuilder, FrameFeatures, FramePlan, FrameTargets,
    KeptNode, KeptPass, PassGpu, PassMakers, PipelineBuildError, PipelineBuilder, RenderWorldData,
    SceneLook, Unmade, Version,
};
pub use pipeline_config::{
    AntiAliasingMode, AutoExposure, ConfigError, DebugSettings, DebugVisualization, OutputSettings,
    QualityTier, RenderConfig, Tonemapping,
};
pub use render_choices::{ExposureChoice, Quality, RenderChoices, SmoothingChoice};
pub use rounding::{Dithering, SceneDithering};
pub use slots::{
    AerialPerspective, Bloom, ClearCoat, ContactShadows, Exposure, GroundLayerSettings,
    GroundLayers, IndirectLight, LampShadows, LightThrough, LitAir, LocalExposure,
    MeshLevelSettings, MeshLevels, Occlusion, Reflections, SkyOpenness, Smoothing, SunShadows,
    Surface, Transparent, WaterBed, WaterReflection, WaterWaves,
};
pub use texture_utils::{
    create_default_metallic_roughness_texture, create_default_normal_texture,
    create_material_sampler, create_solid_color_texture, DefaultTextures,
};

// HDR and post-processing exports
pub use body_shade::{choose_bodies, BodyShade, BodyUniform, MAX_BODIES};

pub use blit::{BlitParams, BlitPipeline, BLIT_SHADER};
pub use hdr_target::{HdrRenderTarget, HDR_DEPTH_FORMAT, HDR_TEXTURE_FORMAT};
pub use tonemapping::{
    ToneMappingMode, ToneMappingPipeline, ToneMappingUniform, TONEMAPPING_SHADER,
};

// Boxes on the screen: the panels and buttons of menus (ADR-0029)
pub use boxes::{BoxBorder, BoxCounters, BoxDraw, ScreenBoxes};

// A picture in the pixels of a fixed view, shown over the window: menus in view pixels (ADR-0131)
pub use pixel_layer::PixelLayer;

// Text on the screen and in the world (ADR-0004)
pub use text::{
    ScreenPlace, ScreenText, TextAlign, TextCounters, TextDraw, TextFacing, TextInWorld, TextLight,
    TextLook, TextOnScreen, TextOutline, TextShadow, TextUnits, WorldText, WorldTextDraw,
    WorldTextFrame, WorldTextPlace, MAX_TEXT_OUTLINE, MAX_WORLD_TEXT_OUTLINE, TEXT_ATLAS_SIZE,
};

// Pictures in the world (ADR-0038)
pub use sprite::{
    PictureRect, Sprite, SpriteBlock, SpriteFacing, SpriteFrame, SpritePicture, SpritePictures,
    SpritePlace, SpriteRow, SpriteRun, SpriteShift, Sprites, PICTURES_PER_DRAW,
};

// Temporal anti-aliasing
pub use tint::Tint;

pub use taa::{
    apply_jitter_to_projection, get_jitter_offset, halton, sample_place, SceneSmoothing,
    SAMPLE_PLACES,
};

// Depth prepass and HiZ exports
pub use depth_prepass::{
    HizParams, HizPyramid, HizPyramidPipeline, HIZ_FORMAT, HIZ_WORKGROUP_SIZE,
};

// Cascaded Shadow Maps exports
pub use csm::{Cascade, CsmConfig, CsmUniform, MAX_CASCADES};

// SSAO exports
pub use ssao::{
    SsaoCameraUniform, SsaoParams, SsaoPipeline, SsaoSettings, DEFAULT_SSAO_RADIUS,
    DEFAULT_SSAO_THICKNESS,
};

// Contact shadows exports
pub use contact_shadows::{ContactShadowSettings, ContactShadowUniform};

// Fog exports
pub use fog::{
    create_fog_bind_group, create_fog_bind_group_layout, FogAway, FogCurve, FogKnot, FogMode,
    FogSettings, FogUniform, MAX_FOG_KNOTS,
};

// Culling exports
pub use culling::{Frustum, FrustumPlane, FrustumPlaneIndex};

// Screen-Space Reflections exports
pub use ssr::{
    SsrCameraParams, SsrParams, SsrPipeline, SsrResolvePipeline, SsrSettings,
    DEFAULT_SSR_MAX_DISTANCE, DEFAULT_SSR_MAX_STEPS, DEFAULT_SSR_REFINEMENT_STEPS,
    DEFAULT_SSR_THICKNESS, SSR_WORKGROUP_SIZE,
};

// Render Pass exports (Node-based architecture)
pub use pass::{
    AAMode, AAPass, BloomPass, DepthPrepass, Node, NodeContext, NodeError, NodeId, OpaquePass,
    PassResources, ShadowDebugPass, ShadowPass, SkyboxPass, SsaoPass, SsrPass, TonemapPass,
    TransparentPass, DEPTH_PREPASS_FORMAT, HDR_FORMAT,
};

/// Version information for the renderer crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
