//! Auto-render system for scene-driven games.
//!
//! This module provides automatic rendering for entities with Mesh, Material,
//! and Transform components. It handles GPU initialization and renders all
//! visible entities each frame using PBR (Physically Based Rendering) lighting.

use crate::core::WindowHandle;
use bevy_ecs::prelude::*;
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;
use vibe_assets::TextureLoader;
use vibe_core::PendingResize;
use vibe_renderer::{
    apply_jitter_to_projection,
    contact_shadows::ContactShadowUniform,
    culling::{CullingConfig, GpuCullingPipeline},
    fog::{FogSettings, FogUniform},
    post_process::PostProcessPipeline,
    scene::{GpuScene, ObjectId},
    shadow::{
        calculate_light_view_proj, FrustumCorners, ShadowLightUniform, ShadowMap,
        ShadowModelUniform, ShadowPipeline, DEFAULT_SHADOW_MAP_SIZE,
    },
    skybox::{create_default_cube_map, CubeMapTexture, Skybox, SkyboxPipeline, SkyboxUniform},
    AmbientLight, BrdfLut, Camera, CameraUniform, DirectionalLight, GpuMesh, IrradianceMap,
    Material, Mesh, MeshData, MeshSource, PbrIndirectPipeline, PbrPipeline, PointLight,
    PrefilterMap, PrimitiveType, RenderContext, ShadowDataUniform, SpotLight, SsrCameraUniform,
    UnlitPipeline,
};
use vibe_ui::draw::DrawList;
use vibe_ui::render::text::TextRenderer;
use wgpu::util::DeviceExt;

/// GPU-compatible camera uniform matching PBR shader layout.
///
/// Layout matches `pbr_forward.wgsl` `CameraUniform`:
/// - `view_proj`: mat4x4<f32>
/// - `camera_position`: vec3<f32>
/// - _padding: f32
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PbrCameraUniform {
    view_proj: [[f32; 4]; 4],
    camera_position: [f32; 4], // xyz = position, w = padding
}

impl PbrCameraUniform {
    fn new() -> Self {
        Self {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_position: [0.0, 0.0, 0.0, 0.0],
        }
    }

    fn update(&mut self, view: Mat4, projection: Mat4, camera_pos: Vec3) {
        self.view_proj = (projection * view).to_cols_array_2d();
        self.camera_position = [camera_pos.x, camera_pos.y, camera_pos.z, 0.0];
    }
}

/// GPU-compatible lighting uniform matching PBR shader layout.
///
/// Layout matches `pbr_forward.wgsl` `LightingUniform`:
/// - `ambient_color`: vec3<f32>
/// - `ambient_intensity`: f32
/// - `num_directional_lights`: u32
/// - `num_point_lights`: u32
/// - `num_spot_lights`: u32
/// - _padding: u32
/// - `directional_lights`: array<`DirectionalLight`, 4>
/// - `point_lights`: array<`PointLight`, 64>
/// - `spot_lights`: array<`SpotLight`, 32>
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PbrLightingUniform {
    // Ambient light
    ambient_color: [f32; 3],
    ambient_intensity: f32,
    // Light counts
    num_directional: u32,
    num_point: u32,
    num_spot: u32,
    _padding: u32,
    // Light arrays
    directional_lights: [PbrDirectionalLight; 4],
    point_lights: [PbrPointLight; 64],
    spot_lights: [PbrSpotLight; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PbrDirectionalLight {
    direction: [f32; 3],
    _padding0: f32,
    color: [f32; 3],
    intensity: f32,
}

impl Default for PbrDirectionalLight {
    fn default() -> Self {
        Self {
            direction: [0.0, -1.0, 0.0],
            _padding0: 0.0,
            color: [0.0, 0.0, 0.0],
            intensity: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PbrPointLight {
    position: [f32; 3],
    range: f32,
    color: [f32; 3],
    intensity: f32,
}

impl Default for PbrPointLight {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            range: 10.0,
            color: [0.0, 0.0, 0.0],
            intensity: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PbrSpotLight {
    position: [f32; 3],
    range: f32,
    direction: [f32; 3],
    inner_cone_cos: f32,
    color: [f32; 3],
    outer_cone_cos: f32,
    intensity: f32,
    _padding0: f32,
    _padding1: f32,
    _padding2: f32,
}

impl Default for PbrSpotLight {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            range: 10.0,
            direction: [0.0, -1.0, 0.0],
            inner_cone_cos: 0.9,
            color: [0.0, 0.0, 0.0],
            outer_cone_cos: 0.7,
            intensity: 0.0,
            _padding0: 0.0,
            _padding1: 0.0,
            _padding2: 0.0,
        }
    }
}

impl PbrLightingUniform {
    fn new() -> Self {
        Self {
            ambient_color: [0.1, 0.1, 0.1],
            ambient_intensity: 1.0,
            num_directional: 0,
            num_point: 0,
            num_spot: 0,
            _padding: 0,
            directional_lights: [PbrDirectionalLight::default(); 4],
            point_lights: [PbrPointLight::default(); 64],
            spot_lights: [PbrSpotLight::default(); 32],
        }
    }

    fn set_ambient(&mut self, color: Vec3, intensity: f32) {
        self.ambient_color = [color.x, color.y, color.z];
        self.ambient_intensity = intensity;
    }

    fn add_directional(&mut self, direction: Vec3, color: Vec3, intensity: f32) {
        let idx = self.num_directional as usize;
        if idx < 4 {
            let dir = direction.normalize_or_zero();
            self.directional_lights[idx] = PbrDirectionalLight {
                direction: [dir.x, dir.y, dir.z],
                _padding0: 0.0,
                color: [color.x, color.y, color.z],
                intensity,
            };
            self.num_directional += 1;
        }
    }

    fn add_point(&mut self, position: Vec3, color: Vec3, intensity: f32, range: f32) {
        let idx = self.num_point as usize;
        if idx < 64 {
            self.point_lights[idx] = PbrPointLight {
                position: [position.x, position.y, position.z],
                range,
                color: [color.x, color.y, color.z],
                intensity,
            };
            self.num_point += 1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_spot(
        &mut self,
        position: Vec3,
        direction: Vec3,
        color: Vec3,
        intensity: f32,
        range: f32,
        inner_angle: f32,
        outer_angle: f32,
    ) {
        let idx = self.num_spot as usize;
        if idx < 32 {
            let dir = direction.normalize_or_zero();
            self.spot_lights[idx] = PbrSpotLight {
                position: [position.x, position.y, position.z],
                range,
                direction: [dir.x, dir.y, dir.z],
                inner_cone_cos: inner_angle.cos(),
                color: [color.x, color.y, color.z],
                outer_cone_cos: outer_angle.cos(),
                intensity,
                _padding0: 0.0,
                _padding1: 0.0,
                _padding2: 0.0,
            };
            self.num_spot += 1;
        }
    }
}

/// GPU-compatible model uniform matching PBR shader layout.
///
/// Layout matches `pbr_forward.wgsl` `ModelUniform`:
/// - model: mat4x4<f32>
/// - `normal_matrix`: mat4x4<f32>
/// - `base_color`: vec4<f32>
/// - `metallic_roughness`: vec4<f32> (metallic, roughness, `emissive_strength`, `normal_scale`)
/// - `emissive_color`: vec3<f32> + _padding: f32
/// - `texture_params`: vec4<f32> (`texture_flags`, `ao_strength`, padding, padding)
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PbrModelUniform {
    model: [[f32; 4]; 4],
    normal_matrix: [[f32; 4]; 4],
    base_color: [f32; 4],
    metallic_roughness: [f32; 4], // x=metallic, y=roughness, z=emissive_strength, w=normal_scale
    emissive_color: [f32; 4],     // xyz=color, w=padding
    texture_params: [f32; 4],     // x=texture_flags (as f32), y=ao_strength, z,w=padding
}

impl PbrModelUniform {
    fn new() -> Self {
        Self {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            normal_matrix: Mat4::IDENTITY.to_cols_array_2d(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            metallic_roughness: [0.0, 0.5, 0.0, 1.0], // metallic=0, roughness=0.5, emissive=0, normal_scale=1
            emissive_color: [0.0, 0.0, 0.0, 0.0],
            texture_params: [0.0, 1.0, 0.0, 0.0], // no textures, ao_strength=1
        }
    }

    fn from_material(material: &Material) -> Self {
        // Calculate texture flags based on which textures are present
        use vibe_renderer::material::TextureFlags;
        let mut texture_flags: u32 = 0;
        if material.base_color_texture.is_some() {
            texture_flags |= TextureFlags::HAS_BASE_COLOR;
        }
        if material.metallic_roughness_texture.is_some() {
            texture_flags |= TextureFlags::HAS_METALLIC_ROUGHNESS;
        }
        if material.normal_texture.is_some() {
            texture_flags |= TextureFlags::HAS_NORMAL;
        }
        if material.emissive_texture.is_some() {
            texture_flags |= TextureFlags::HAS_EMISSIVE;
        }
        if material.ao_texture.is_some() {
            texture_flags |= TextureFlags::HAS_OCCLUSION;
        }

        Self {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            normal_matrix: Mat4::IDENTITY.to_cols_array_2d(),
            base_color: material.base_color.to_array(),
            metallic_roughness: [
                material.metallic,
                material.roughness,
                material.emissive_intensity,
                material.normal_scale,
            ],
            emissive_color: [
                material.emissive.x,
                material.emissive.y,
                material.emissive.z,
                0.0, // padding
            ],
            texture_params: [
                f32::from_bits(texture_flags),
                material.ao_strength,
                0.0,
                0.0,
            ],
        }
    }

    fn with_transform(mut self, transform: Mat4) -> Self {
        self.model = transform.to_cols_array_2d();
        self.normal_matrix = transform.inverse().transpose().to_cols_array_2d();
        self
    }
}

/// Debug overlay for displaying runtime information on screen.
///
/// Add lines of text to display in the top-left corner of the screen.
/// The overlay is rendered after post-processing.
#[derive(Resource, Default)]
pub struct DebugOverlay {
    /// Lines of text to display.
    pub lines: Vec<String>,
}

impl DebugOverlay {
    /// Creates an empty debug overlay.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all lines.
    pub fn clear(&mut self) {
        self.lines.clear();
    }

    /// Adds a line of text.
    pub fn add_line(&mut self, text: impl Into<String>) {
        self.lines.push(text.into());
    }

    /// Sets a line at the given index, extending the list if needed.
    pub fn set_line(&mut self, index: usize, text: impl Into<String>) {
        let text = text.into();
        if index >= self.lines.len() {
            self.lines.resize(index + 1, String::new());
        }
        self.lines[index] = text;
    }
}

/// Resource that holds the auto-render state.
#[derive(Resource)]
pub struct AutoRenderState {
    pub context: RenderContext,
    // PBR pipeline and resources
    pub pbr_pipeline: PbrPipeline,
    pub pbr_camera_buffer: wgpu::Buffer,
    pub pbr_camera_bind_group: wgpu::BindGroup,
    pub lighting_buffer: wgpu::Buffer,
    pub lighting_bind_group: wgpu::BindGroup,
    pub pbr_model_buffer: wgpu::Buffer,
    pub pbr_model_bind_group: wgpu::BindGroup,
    // Shadow mapping resources
    pub shadow_map: ShadowMap,
    pub shadow_pipeline: ShadowPipeline,
    pub shadow_light_buffer: wgpu::Buffer,
    pub shadow_light_bind_group: wgpu::BindGroup,
    pub shadow_model_buffer: wgpu::Buffer,
    pub shadow_model_bind_group: wgpu::BindGroup,
    /// The light view-projection matrix for the current frame's shadow pass.
    /// This is stored so it can be passed to the PBR pass for shadow sampling.
    pub shadow_light_view_proj: Mat4,
    /// Shadow data buffer for PBR shader
    pub shadow_data_buffer: wgpu::Buffer,
    /// Contact shadow uniform buffer for PBR shader
    pub contact_shadow_buffer: wgpu::Buffer,
    /// Depth sampler for contact shadow ray marching
    pub depth_sampler: wgpu::Sampler,
    /// Shadow bind group (group 3) - includes shadow map and contact shadow data
    pub shadow_bind_group: wgpu::BindGroup,
    /// Material texture bind group (group 4)
    pub material_texture_bind_group: wgpu::BindGroup,
    /// Default white texture for materials without textures
    pub default_white_texture: wgpu::Texture,
    pub default_white_view: wgpu::TextureView,
    /// Default normal texture (flat normal)
    pub default_normal_texture: wgpu::Texture,
    pub default_normal_view: wgpu::TextureView,
    /// Default metallic-roughness texture
    pub default_mr_texture: wgpu::Texture,
    pub default_mr_view: wgpu::TextureView,
    /// Material texture sampler
    pub material_sampler: wgpu::Sampler,
    // Fallback unlit pipeline (kept for compatibility)
    #[allow(dead_code)]
    pub unlit_pipeline: UnlitPipeline,
    #[allow(dead_code)]
    pub unlit_camera_buffer: wgpu::Buffer,
    #[allow(dead_code)]
    pub unlit_camera_bind_group: wgpu::BindGroup,
    #[allow(dead_code)]
    pub unlit_model_buffer: wgpu::Buffer,
    #[allow(dead_code)]
    pub unlit_model_bind_group: wgpu::BindGroup,
    // Shared resources
    pub depth_texture: wgpu::TextureView,
    /// Cached GPU meshes
    pub cube_mesh: GpuMesh,
    pub sphere_mesh: GpuMesh,
    pub plane_mesh: GpuMesh,
    /// Texture cache: path -> (GPU texture, texture view)
    pub texture_cache: HashMap<String, (wgpu::Texture, wgpu::TextureView)>,
    /// Material bind group cache: (`base_color_path`, `mr_path`, `normal_path`) -> bind group
    #[allow(clippy::type_complexity)]
    pub material_bind_group_cache:
        HashMap<(Option<String>, Option<String>, Option<String>), wgpu::BindGroup>,
    // Skybox resources
    pub skybox_pipeline: SkyboxPipeline,
    pub skybox_uniform_buffer: wgpu::Buffer,
    pub skybox_uniform_bind_group: wgpu::BindGroup,
    /// Default cube map for procedural skybox (must be kept alive for bind group to be valid)
    pub skybox_default_cube_map: CubeMapTexture,
    pub skybox_texture_bind_group: wgpu::BindGroup,

    // Full IBL resources
    /// BRDF Look-Up Table for split-sum IBL approximation
    pub brdf_lut: BrdfLut,
    /// Irradiance map for diffuse IBL (pre-convolved environment)
    pub irradiance_map: IrradianceMap,
    /// Pre-filtered environment map for specular IBL with roughness-based mip levels
    pub prefilter_map: PrefilterMap,
    /// Full IBL bind group for PBR shader (group 5): BRDF LUT + irradiance + prefilter
    pub ibl_bind_group: wgpu::BindGroup,

    // Fog resources
    /// Fog uniform buffer for PBR shader (group 6)
    pub fog_buffer: wgpu::Buffer,
    /// Fog bind group for PBR shader (group 6)
    pub fog_bind_group: wgpu::BindGroup,

    // Post-processing resources
    /// Post-processing pipeline with HDR rendering and bloom
    pub post_process: PostProcessPipeline,

    // Debug overlay text renderer
    /// Text renderer for debug overlay
    pub text_renderer: TextRenderer,
    /// Window scale factor for `HiDPI` displays
    pub scale_factor: f32,

    // ===== GPU-Driven Rendering (Optional) =====
    //
    // These fields enable GPU-driven rendering with indirect draw calls.
    // When enabled, entities are synced to GPU storage buffers, frustum
    // culling runs on the GPU, and rendering uses a single indirect draw call.
    /// GPU scene manager for persistent object/material storage buffers.
    /// None when GPU-driven rendering is disabled.
    pub gpu_scene: Option<GpuScene>,

    /// GPU frustum culling pipeline using compute shaders.
    /// None when GPU-driven rendering is disabled.
    pub culling_pipeline: Option<GpuCullingPipeline>,

    /// PBR indirect rendering pipeline for GPU-driven draw calls.
    /// None when GPU-driven rendering is disabled.
    pub pbr_indirect_pipeline: Option<PbrIndirectPipeline>,

    /// Scene bind group for indirect rendering (group 7).
    /// Connects GPU scene storage buffers to the indirect pipeline.
    pub indirect_scene_bind_group: Option<wgpu::BindGroup>,

    /// Empty model bind group for indirect rendering (group 2 is unused).
    pub indirect_empty_model_bind_group: Option<wgpu::BindGroup>,

    /// Mapping from ECS Entity to GPU scene `ObjectId`.
    /// Used to track which entities have been added to the GPU scene.
    pub entity_to_object: HashMap<Entity, ObjectId>,

    /// Whether to use GPU-driven rendering path.
    /// When true, `render_frame()` uses `render_scene_indirect()` instead of per-object draws.
    /// Note: Currently disabled; per-object rendering is used instead.
    pub use_gpu_rendering: bool,
}

impl AutoRenderState {
    /// Creates a new auto-render state from a window.
    #[allow(clippy::too_many_lines)]
    pub fn new(window: &winit::window::Window) -> Result<Self, String> {
        let context = pollster::block_on(RenderContext::new(window))
            .map_err(|e| format!("Failed to create render context: {e}"))?;

        let depth_format = wgpu::TextureFormat::Depth32Float;

        // HDR format for post-processing pipeline
        let hdr_format = wgpu::TextureFormat::Rgba16Float;

        // Create PBR pipeline (uses HDR format for post-processing)
        let pbr_pipeline = PbrPipeline::new(&context.device, hdr_format, Some(depth_format));

        // Create PBR camera buffer and bind group
        let pbr_camera_uniform = PbrCameraUniform::new();
        let pbr_camera_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("PBR Camera Buffer"),
                    contents: bytemuck::cast_slice(&[pbr_camera_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let pbr_camera_bind_group =
            pbr_pipeline.create_camera_bind_group(&context.device, &pbr_camera_buffer);

        // Create lighting buffer and bind group
        let lighting_uniform = PbrLightingUniform::new();
        let lighting_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Lighting Buffer"),
                    contents: bytemuck::cast_slice(&[lighting_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let lighting_bind_group =
            pbr_pipeline.create_lighting_bind_group(&context.device, &lighting_buffer);

        // Create PBR model buffer and bind group
        let pbr_model_uniform = PbrModelUniform::new();
        let pbr_model_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("PBR Model Buffer"),
                    contents: bytemuck::cast_slice(&[pbr_model_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let pbr_model_bind_group =
            pbr_pipeline.create_model_bind_group(&context.device, &pbr_model_buffer);

        // Create shadow map and pipeline
        let shadow_map = ShadowMap::new(&context.device, DEFAULT_SHADOW_MAP_SIZE);
        let shadow_pipeline = ShadowPipeline::new(&context.device);

        // Create shadow light uniform buffer and bind group
        let shadow_light_uniform = ShadowLightUniform::default();
        let shadow_light_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Shadow Light Buffer"),
                    contents: bytemuck::cast_slice(&[shadow_light_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let shadow_light_bind_group =
            shadow_pipeline.create_light_bind_group(&context.device, &shadow_light_buffer);

        // Create shadow model uniform buffer and bind group
        let shadow_model_uniform = ShadowModelUniform::default();
        let shadow_model_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Shadow Model Buffer"),
                    contents: bytemuck::cast_slice(&[shadow_model_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let shadow_model_bind_group =
            shadow_pipeline.create_model_bind_group(&context.device, &shadow_model_buffer);

        // Create shadow data buffer for PBR shader
        let shadow_data_uniform = ShadowDataUniform::new();
        let shadow_data_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Shadow Data Buffer"),
                    contents: bytemuck::cast_slice(&[shadow_data_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });

        // Create contact shadow uniform buffer for PBR shader
        let contact_shadow_uniform = ContactShadowUniform::default();
        let contact_shadow_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Contact Shadow Buffer"),
                    contents: bytemuck::cast_slice(&[contact_shadow_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });

        // Create depth sampler for contact shadow ray marching
        let depth_sampler = context.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Contact Shadow Depth Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        // Create default textures for materials
        // White texture (1x1 RGBA, fully opaque white)
        let default_white_texture = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Default White Texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        context.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &default_white_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255u8, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let default_white_view =
            default_white_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Default normal texture (flat normal: RGB = 0.5, 0.5, 1.0)
        let default_normal_texture = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Default Normal Texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        context.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &default_normal_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[128u8, 128, 255, 255], // Flat normal pointing up (0.5, 0.5, 1.0)
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let default_normal_view =
            default_normal_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Default metallic-roughness texture (non-metallic, medium roughness)
        // G channel = roughness = 0.5, B channel = metallic = 0.0
        let default_mr_texture = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Default Metallic-Roughness Texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        context.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &default_mr_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0u8, 128, 0, 255], // R=0 (unused), G=roughness, B=metallic, A=1
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let default_mr_view =
            default_mr_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create material texture sampler
        let material_sampler = context.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Material Texture Sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        // Create material texture bind group (group 4)
        let material_texture_bind_group = pbr_pipeline.create_material_texture_bind_group(
            &context.device,
            &default_white_view,
            &default_mr_view,
            &default_normal_view,
            &material_sampler,
        );

        // Create fallback unlit pipeline
        let unlit_pipeline = UnlitPipeline::new_with_depth(
            &context.device,
            context.surface_format(),
            Some(depth_format),
        );

        // Create unlit camera buffer
        let unlit_camera_uniform = CameraUniform::new();
        let unlit_camera_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Unlit Camera Buffer"),
                    contents: bytemuck::cast_slice(&[unlit_camera_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let unlit_camera_bind_group =
            context
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Unlit Camera Bind Group"),
                    layout: &unlit_pipeline.camera_bind_group_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: unlit_camera_buffer.as_entire_binding(),
                    }],
                });

        // Create unlit model buffer
        let unlit_model_uniform = vibe_renderer::ModelUniform::new();
        let unlit_model_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Unlit Model Buffer"),
                    contents: bytemuck::cast_slice(&[unlit_model_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let unlit_model_bind_group = context
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Unlit Model Bind Group"),
                layout: &unlit_pipeline.model_bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: unlit_model_buffer.as_entire_binding(),
                }],
            });

        // Create depth texture
        let depth_texture = create_depth_texture(
            &context.device,
            context.surface_config.width,
            context.surface_config.height,
        );

        // Create shadow bind group (group 3) with contact shadow support
        // This needs to be after depth texture creation since contact shadows sample the depth buffer
        let shadow_bind_group = pbr_pipeline.create_shadow_bind_group(
            &context.device,
            &shadow_map.view,
            &shadow_map.sampler,
            &shadow_data_buffer,
            &contact_shadow_buffer,
            &depth_texture,
            &depth_sampler,
        );

        // Pre-create common meshes
        let cube_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::cube());
        let sphere_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::sphere_default());
        let plane_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::plane());

        // Create skybox pipeline and resources (uses HDR format for post-processing)
        let skybox_pipeline = SkyboxPipeline::new(&context.device, hdr_format, Some(depth_format));

        let skybox_uniform = SkyboxUniform::new();
        let skybox_uniform_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Skybox Uniform Buffer"),
                    contents: bytemuck::cast_slice(&[skybox_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });

        let skybox_uniform_bind_group =
            context
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Skybox Uniform Bind Group"),
                    layout: &skybox_pipeline.uniform_bind_group_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: skybox_uniform_buffer.as_entire_binding(),
                    }],
                });

        // Create default procedural skybox cube map
        let default_cube_map = create_default_cube_map(&context.device, &context.queue);
        let skybox_texture_bind_group =
            context
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Skybox Texture Bind Group"),
                    layout: &skybox_pipeline.texture_bind_group_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&default_cube_map.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&default_cube_map.sampler),
                        },
                    ],
                });

        // Generate full IBL textures
        // Note: This takes a few seconds at startup but provides high-quality environment lighting
        log::info!("Generating IBL textures (BRDF LUT, irradiance map, prefilter map)...");

        // BRDF LUT - pre-computed specular BRDF integration (512x512, ~100-500ms)
        let brdf_lut = BrdfLut::generate(&context.device, &context.queue);

        // Irradiance map - diffuse environment lighting (32x32 per face)
        let irradiance_map = IrradianceMap::default_procedural(&context.device, &context.queue);

        // Prefilter map - specular environment with roughness mip levels (256x256 base, 6 mips)
        let prefilter_map =
            PrefilterMap::generate(&context.device, &context.queue, &default_cube_map);

        log::info!("IBL textures generated successfully");

        // Create full IBL bind group for PBR shader (group 5)
        let ibl_bind_group = PbrPipeline::create_ibl_bind_group(
            &context.device,
            &pbr_pipeline.skybox_bind_group_layout,
            &brdf_lut,
            &irradiance_map,
            &prefilter_map,
        );

        // Create fog buffer and bind group (group 6)
        // Default fog settings (disabled)
        let fog_uniform = FogUniform::from(&FogSettings::default());
        let fog_buffer = context
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Fog Buffer"),
                contents: bytemuck::cast_slice(&[fog_uniform]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let fog_bind_group = pbr_pipeline.create_fog_bind_group(&context.device, &fog_buffer);

        // Create post-processing pipeline with HDR + bloom
        let post_process = PostProcessPipeline::new(
            &context.device,
            &context.queue,
            context.surface_config.width,
            context.surface_config.height,
            context.surface_format(),
        );
        log::info!("Post-processing pipeline created with bloom support");

        // Create text renderer for debug overlay
        let mut text_renderer =
            TextRenderer::new(&context.device, &context.queue, context.surface_format());
        text_renderer.set_screen_size(context.surface_config.width, context.surface_config.height);
        // Set scale factor for HiDPI displays
        #[allow(clippy::cast_possible_truncation)] // scale_factor is typically 1.0-4.0
        let scale_factor = window.scale_factor() as f32;
        text_renderer.set_scale_factor(scale_factor);
        log::info!("Debug text renderer initialized (scale_factor: {scale_factor})");

        Ok(Self {
            context,
            pbr_pipeline,
            pbr_camera_buffer,
            pbr_camera_bind_group,
            lighting_buffer,
            lighting_bind_group,
            pbr_model_buffer,
            pbr_model_bind_group,
            shadow_map,
            shadow_pipeline,
            shadow_light_buffer,
            shadow_light_bind_group,
            shadow_model_buffer,
            shadow_model_bind_group,
            shadow_light_view_proj: Mat4::IDENTITY,
            shadow_data_buffer,
            contact_shadow_buffer,
            depth_sampler,
            shadow_bind_group,
            material_texture_bind_group,
            default_white_texture,
            default_white_view,
            default_normal_texture,
            default_normal_view,
            default_mr_texture,
            default_mr_view,
            material_sampler,
            unlit_pipeline,
            unlit_camera_buffer,
            unlit_camera_bind_group,
            unlit_model_buffer,
            unlit_model_bind_group,
            depth_texture,
            cube_mesh,
            sphere_mesh,
            plane_mesh,
            texture_cache: HashMap::new(),
            material_bind_group_cache: HashMap::new(),
            skybox_pipeline,
            skybox_uniform_buffer,
            skybox_uniform_bind_group,
            skybox_default_cube_map: default_cube_map,
            skybox_texture_bind_group,
            brdf_lut,
            irradiance_map,
            prefilter_map,
            ibl_bind_group,
            fog_buffer,
            fog_bind_group,
            post_process,
            text_renderer,
            scale_factor,
            // GPU-driven rendering (disabled by default)
            gpu_scene: None,
            culling_pipeline: None,
            pbr_indirect_pipeline: None,
            indirect_scene_bind_group: None,
            indirect_empty_model_bind_group: None,
            entity_to_object: HashMap::new(),
            use_gpu_rendering: false,
        })
    }

    /// Enables GPU-driven rendering with indirect draw calls.
    ///
    /// This initializes the GPU scene, culling pipeline, and indirect rendering
    /// pipeline. Once enabled, entities with Transform+Mesh+Material will be
    /// synced to GPU storage buffers, frustum culling runs on the GPU, and
    /// rendering uses indirect draw calls for improved performance.
    ///
    /// # Performance
    ///
    /// GPU-driven rendering is most beneficial for scenes with many objects
    /// (hundreds to thousands). For small scenes, the per-object path may
    /// be faster due to lower overhead.
    ///
    /// # Example
    ///
    /// ```ignore
    /// // Enable during initialization
    /// if let Some(mut state) = world.get_resource_mut::<AutoRenderState>() {
    ///     state.enable_gpu_rendering();
    /// }
    /// ```
    pub fn enable_gpu_rendering(&mut self) {
        if self.gpu_scene.is_some() {
            log::debug!("GPU rendering already enabled");
            return;
        }

        log::info!("Enabling GPU-driven rendering...");

        let device = &self.context.device;
        let hdr_format = wgpu::TextureFormat::Rgba16Float;
        let depth_format = wgpu::TextureFormat::Depth32Float;

        // Create GPU scene for persistent storage buffers
        let gpu_scene = GpuScene::new(device);

        // Create GPU culling pipeline with default config
        let culling_config = CullingConfig::default();
        let culling_pipeline = GpuCullingPipeline::new(device, culling_config);

        // Create PBR indirect pipeline (uses HDR format for post-processing)
        let pbr_indirect_pipeline =
            PbrIndirectPipeline::new(device, hdr_format, Some(depth_format));

        // Create empty model bind group for indirect rendering
        let empty_model_bind_group = pbr_indirect_pipeline.create_empty_model_bind_group(device);

        self.gpu_scene = Some(gpu_scene);
        self.culling_pipeline = Some(culling_pipeline);
        self.pbr_indirect_pipeline = Some(pbr_indirect_pipeline);
        self.indirect_empty_model_bind_group = Some(empty_model_bind_group);
        self.use_gpu_rendering = true;

        log::info!("GPU-driven rendering enabled");
    }

    /// Disables GPU-driven rendering and reverts to per-object draw calls.
    ///
    /// This clears all GPU scene data and releases associated resources.
    /// The per-object rendering path will be used instead.
    pub fn disable_gpu_rendering(&mut self) {
        if self.gpu_scene.is_none() {
            return;
        }

        log::info!("Disabling GPU-driven rendering");

        self.gpu_scene = None;
        self.culling_pipeline = None;
        self.pbr_indirect_pipeline = None;
        self.indirect_scene_bind_group = None;
        self.indirect_empty_model_bind_group = None;
        self.entity_to_object.clear();
        self.use_gpu_rendering = false;
    }

    /// Returns whether GPU-driven rendering is currently enabled.
    #[inline]
    pub fn is_gpu_rendering_enabled(&self) -> bool {
        self.use_gpu_rendering && self.gpu_scene.is_some()
    }

    /// Resizes the depth texture and post-processing pipeline when window size changes.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.depth_texture = create_depth_texture(&self.context.device, width, height);
        self.post_process
            .resize(&self.context.device, &self.context.queue, width, height);
        self.text_renderer.set_screen_size(width, height);
    }

    /// Updates the scale factor for `HiDPI` displays.
    pub fn set_scale_factor(&mut self, scale_factor: f32) {
        self.scale_factor = scale_factor;
        self.text_renderer.set_scale_factor(scale_factor);
    }

    /// Gets the GPU mesh for a given mesh source.
    pub fn get_mesh_for_source(&self, source: &MeshSource) -> Option<&GpuMesh> {
        match source {
            MeshSource::Primitive(prim) => match prim {
                PrimitiveType::Cube => Some(&self.cube_mesh),
                PrimitiveType::Plane => Some(&self.plane_mesh),
                PrimitiveType::Sphere { .. } => Some(&self.sphere_mesh),
                PrimitiveType::Capsule { .. } | PrimitiveType::Cylinder { .. } => None, // Not yet supported
            },
            MeshSource::Asset(_) => None, // Not yet supported
        }
    }

    /// Loads a texture from a file path and caches it.
    /// Returns the texture view, loading from cache if available.
    pub fn load_texture(&mut self, path: &str, is_srgb: bool) -> Option<&wgpu::TextureView> {
        // Check cache first
        if self.texture_cache.contains_key(path) {
            return self.texture_cache.get(path).map(|(_, view)| view);
        }

        // Try to load the texture from file
        let texture_data = match TextureLoader::load_from_file(path) {
            Ok(tex) => tex,
            Err(e) => {
                log::warn!("Failed to load texture '{path}': {e}");
                return None;
            }
        };

        // Create GPU texture
        let format = if is_srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        let gpu_texture = self
            .context
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(path),
                size: wgpu::Extent3d {
                    width: texture_data.width(),
                    height: texture_data.height(),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });

        // Upload texture data
        self.context.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &gpu_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            texture_data.data(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * texture_data.width()),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: texture_data.width(),
                height: texture_data.height(),
                depth_or_array_layers: 1,
            },
        );

        let view = gpu_texture.create_view(&wgpu::TextureViewDescriptor::default());
        log::info!(
            "Loaded texture '{}' ({}x{})",
            path,
            texture_data.width(),
            texture_data.height()
        );

        // Cache it
        self.texture_cache
            .insert(path.to_string(), (gpu_texture, view));
        self.texture_cache.get(path).map(|(_, view)| view)
    }

    /// Gets or creates a material texture bind group for the given texture paths.
    /// Returns the bind group to use for rendering.
    pub fn get_or_create_material_bind_group(&mut self, material: &Material) -> &wgpu::BindGroup {
        let key = (
            material.base_color_texture.clone(),
            material.metallic_roughness_texture.clone(),
            material.normal_texture.clone(),
        );

        // Check cache first
        if self.material_bind_group_cache.contains_key(&key) {
            return self.material_bind_group_cache.get(&key).unwrap();
        }

        // Load textures first (before borrowing texture views)
        // Base color is sRGB, normal and MR are linear
        if let Some(ref path) = material.base_color_texture {
            self.load_texture(path, true);
        }
        if let Some(ref path) = material.metallic_roughness_texture {
            self.load_texture(path, false);
        }
        if let Some(ref path) = material.normal_texture {
            self.load_texture(path, false);
        }

        // Now get texture views (or defaults)
        let base_color_view = material
            .base_color_texture
            .as_ref()
            .and_then(|p| self.texture_cache.get(p))
            .map_or(&self.default_white_view, |(_, view)| view);

        let mr_view = material
            .metallic_roughness_texture
            .as_ref()
            .and_then(|p| self.texture_cache.get(p))
            .map_or(&self.default_mr_view, |(_, view)| view);

        let normal_view = material
            .normal_texture
            .as_ref()
            .and_then(|p| self.texture_cache.get(p))
            .map_or(&self.default_normal_view, |(_, view)| view);

        // Create bind group
        let bind_group = self.pbr_pipeline.create_material_texture_bind_group(
            &self.context.device,
            base_color_view,
            mr_view,
            normal_view,
            &self.material_sampler,
        );

        // Cache it
        self.material_bind_group_cache
            .insert(key.clone(), bind_group);
        self.material_bind_group_cache.get(&key).unwrap()
    }

    // Note: sync_entities_to_gpu_scene and update_indirect_scene_bind_group are
    // prepared for GPU-driven rendering but require additional refactoring to
    // resolve borrowing issues. The GPU scene infrastructure is in place and
    // can be used when the full indirect rendering pipeline is integrated.
    //
    // The key components are:
    // - GpuScene: Persistent storage for objects and materials
    // - GpuCullingPipeline: Compute-based frustum culling
    // - PbrIndirectPipeline: Indirect draw call rendering
    //
    // To enable GPU rendering in the future:
    // 1. Extract entity data into a separate structure before sync
    // 2. Perform mesh lookups before acquiring gpu_scene borrow
    // 3. Batch updates to minimize GPU buffer writes
}

// Note: GPU indirect rendering is available via the `render_scene_indirect_internal` function
// but is currently disabled due to complexity. The per-object rendering path is used instead.
// When GPU rendering is fully integrated, this function can be called from render_frame.

fn create_depth_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Auto-Render Depth Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Data needed to render an entity.
#[derive(Clone)]
struct RenderableEntity {
    transform: vibe_core::Transform,
    material: Material,
    mesh_source: MeshSource,
}

/// Light data collected from the world.
struct CollectedLights {
    ambient: Option<AmbientLight>,
    directional: Vec<DirectionalLight>,
    point: Vec<(Vec3, PointLight)>,
    spot: Vec<(Vec3, SpotLight)>,
}

/// Sets up the auto-render callback for the Game builder.
pub fn setup_auto_render(app: &mut crate::core::App) {
    let mut render_initialized = false;

    app.set_render_callback(move |world| {
        // Initialize renderer on first frame
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                match AutoRenderState::new(window_handle.window()) {
                    Ok(state) => {
                        world.insert_resource(state);
                        render_initialized = true;
                        log::info!("Auto-render initialized with PBR lighting");
                    }
                    Err(e) => {
                        log::error!("Failed to initialize auto-render: {e}");
                        return;
                    }
                }
            }
            return;
        }

        // Handle resize from window events
        if let Some(pending_resize) = world.get_resource::<PendingResize>().copied() {
            let (width, height) = (pending_resize.0, pending_resize.1);
            if width > 0 && height > 0 {
                if let Some(mut state) = world.get_resource_mut::<AutoRenderState>() {
                    log::debug!("Handling resize to {width}x{height}");
                    state.context.resize(width, height);
                    state.resize(width, height);
                }
            }
            world.remove_resource::<PendingResize>();
        }

        // Render frame
        render_frame(world);
    });
}

/// Collects all lights from the world.
fn collect_lights(world: &mut World) -> CollectedLights {
    // Get ambient light resource
    let ambient = world.get_resource::<AmbientLight>().cloned();

    // Collect directional lights
    let directional: Vec<_> = {
        let mut query = world.query::<&DirectionalLight>();
        query.iter(world).cloned().collect()
    };

    // Collect point lights with their positions
    let point: Vec<_> = {
        let mut query = world.query::<(&vibe_core::Transform, &PointLight)>();
        query
            .iter(world)
            .map(|(t, light)| (t.position, light.clone()))
            .collect()
    };

    // Collect spot lights with their positions
    let spot: Vec<_> = {
        let mut query = world.query::<(&vibe_core::Transform, &SpotLight)>();
        query
            .iter(world)
            .map(|(t, light)| (t.position, light.clone()))
            .collect()
    };

    CollectedLights {
        ambient,
        directional,
        point,
        spot,
    }
}

/// Finds the first directional light that casts shadows.
fn find_shadow_casting_light(lights: &CollectedLights) -> Option<&DirectionalLight> {
    lights.directional.iter().find(|light| light.cast_shadows)
}

/// Creates a frustum approximation for shadow mapping based on shadow distance.
///
/// The `shadow_distance` parameter controls how far from the camera shadows extend.
/// A larger value covers more area but reduces shadow quality (less texels per unit).
///
/// # Arguments
///
/// * `shadow_distance` - Maximum distance from origin where shadows are rendered
fn create_shadow_frustum(shadow_distance: f32) -> FrustumCorners {
    // Create a bounding box centered at origin that covers the shadow distance
    // The box extends shadow_distance in each direction on X/Z
    // and from ground level up to a reasonable height
    let half_size = shadow_distance;
    let min_y = -shadow_distance * 0.1; // Small buffer below ground
    let max_y = shadow_distance * 0.5; // Height proportional to distance

    FrustumCorners {
        near: [
            Vec3::new(-half_size, min_y, -half_size), // bottom-left
            Vec3::new(half_size, min_y, -half_size),  // bottom-right
            Vec3::new(half_size, max_y, -half_size),  // top-right
            Vec3::new(-half_size, max_y, -half_size), // top-left
        ],
        far: [
            Vec3::new(-half_size, min_y, half_size), // bottom-left
            Vec3::new(half_size, min_y, half_size),  // bottom-right
            Vec3::new(half_size, max_y, half_size),  // top-right
            Vec3::new(-half_size, max_y, half_size), // top-left
        ],
    }
}

/// Builds the lighting uniform from collected lights.
fn build_lighting_uniform(lights: &CollectedLights) -> PbrLightingUniform {
    let mut uniform = PbrLightingUniform::new();

    // Set ambient light
    if let Some(ref ambient) = lights.ambient {
        uniform.set_ambient(ambient.color, ambient.intensity);
    } else {
        // Default ambient if none specified
        uniform.set_ambient(Vec3::new(0.1, 0.1, 0.1), 1.0);
    }

    // Add directional lights
    for light in &lights.directional {
        uniform.add_directional(light.direction, light.color, light.intensity);
    }

    // Add point lights
    for (position, light) in &lights.point {
        uniform.add_point(*position, light.color, light.intensity, light.range);
    }

    // Add spot lights
    for (position, light) in &lights.spot {
        uniform.add_spot(
            *position,
            light.direction,
            light.color,
            light.intensity,
            light.range,
            light.inner_angle,
            light.outer_angle,
        );
    }

    // If no lights in scene, add a default directional light
    if lights.directional.is_empty() && lights.point.is_empty() && lights.spot.is_empty() {
        // Add a default sun-like directional light
        uniform.add_directional(Vec3::new(-0.3, -1.0, -0.5).normalize(), Vec3::ONE, 1.0);
        log::debug!("No lights in scene, using default directional light");
    }

    uniform
}

/// Renders a frame with all Mesh+Material entities using PBR lighting.
#[allow(clippy::too_many_lines)]
fn render_frame(world: &mut World) {
    // Collect camera data
    let camera_data: Option<(Mat4, Mat4, Vec3)> = {
        let mut query = world.query::<(&vibe_core::Transform, &Camera)>();
        query.iter(world).next().map(|(transform, camera)| {
            // Look at origin from camera position
            // TODO: Add a 'target' field to Camera component for proper look-at support
            let view = Mat4::look_at_rh(transform.position, Vec3::ZERO, Vec3::Y);
            let state = world.get_resource::<AutoRenderState>().unwrap();
            #[allow(clippy::cast_precision_loss)] // dimensions fit in f32
            let aspect = state.context.surface_config.width as f32
                / state.context.surface_config.height as f32;
            let projection = match &camera.projection {
                vibe_renderer::Projection::Perspective { fov, near, far, .. } => {
                    Mat4::perspective_rh(*fov, aspect, *near, *far)
                }
                vibe_renderer::Projection::Orthographic {
                    left,
                    right,
                    bottom,
                    top,
                    near,
                    far,
                } => Mat4::orthographic_rh(*left, *right, *bottom, *top, *near, *far),
            };
            (view, projection, transform.position)
        })
    };

    // Default camera if none in scene
    let (view_matrix, projection, camera_position) = camera_data.unwrap_or_else(|| {
        let state = world.get_resource::<AutoRenderState>().unwrap();
        #[allow(clippy::cast_precision_loss)] // dimensions fit in f32
        let aspect =
            state.context.surface_config.width as f32 / state.context.surface_config.height as f32;
        let camera_pos = Vec3::new(0.0, 5.0, 10.0);
        let view = Mat4::look_at_rh(camera_pos, Vec3::ZERO, Vec3::Y);
        let projection = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.1, 1000.0);
        (view, projection, camera_pos)
    });

    // Collect lights from the world
    let lights = collect_lights(world);
    let lighting_uniform = build_lighting_uniform(&lights);

    // Find shadow-casting directional light and calculate light view-projection
    let shadow_light = find_shadow_casting_light(&lights);
    let (light_view_proj, shadow_bias, shadow_resolution) = if let Some(light) = shadow_light {
        // Use the light's shadow settings
        let frustum = create_shadow_frustum(light.shadow_distance);
        let vp = calculate_light_view_proj(light, &frustum);
        (vp, light.shadow_bias, light.shadow_resolution)
    } else {
        (Mat4::IDENTITY, 0.002, DEFAULT_SHADOW_MAP_SIZE)
    };

    // Collect renderable entities
    let entities_to_render: Vec<RenderableEntity> = {
        let mut query = world.query::<(&vibe_core::Transform, &Mesh, &Material)>();
        let entities: Vec<_> = query
            .iter(world)
            .map(|(transform, mesh, material)| RenderableEntity {
                transform: *transform,
                material: material.clone(),
                mesh_source: mesh.source.clone(),
            })
            .collect();
        log::debug!("Auto-render found {} renderable entities", entities.len());
        entities
    };

    // Check if there's a skybox in the scene
    let skybox_intensity: Option<f32> = {
        let mut query = world.query::<&Skybox>();
        query.iter(world).next().map(|s| s.intensity)
    };

    // Pre-create all material bind groups (needs mutable access)
    {
        if let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() {
            for entity in &entities_to_render {
                // This will load textures and create bind groups as needed
                let _ = render_state.get_or_create_material_bind_group(&entity.material);
            }
        }
    }

    let Some(render_state) = world.get_resource::<AutoRenderState>() else {
        return;
    };

    let output = match render_state.context.get_current_texture() {
        Ok(output) => output,
        Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => return,
        Err(e) => {
            log::error!("Surface error: {e:?}");
            return;
        }
    };

    let view = output
        .texture
        .create_view(&wgpu::TextureViewDescriptor::default());

    // === SHADOW PASS ===
    // Render all meshes from the light's perspective into the shadow map
    // Each entity needs its own encoder+submit to ensure buffer updates are visible
    if shadow_light.is_some() && !entities_to_render.is_empty() {
        // Update shadow light uniform (shared across all entities)
        let shadow_light_uniform = ShadowLightUniform::new(light_view_proj);
        render_state.context.queue.write_buffer(
            &render_state.shadow_light_buffer,
            0,
            bytemuck::cast_slice(&[shadow_light_uniform]),
        );

        let mut is_first_shadow = true;

        for entity in &entities_to_render {
            // Calculate model matrix for this entity
            let model_matrix = Mat4::from_scale_rotation_translation(
                entity.transform.scale,
                entity.transform.rotation,
                entity.transform.position,
            );

            // Update shadow model uniform
            let shadow_model_uniform = ShadowModelUniform::new(model_matrix);
            render_state.context.queue.write_buffer(
                &render_state.shadow_model_buffer,
                0,
                bytemuck::cast_slice(&[shadow_model_uniform]),
            );

            // Create encoder for this entity
            let mut shadow_encoder = render_state.context.device.create_command_encoder(
                &wgpu::CommandEncoderDescriptor {
                    label: Some("Shadow Pass Encoder"),
                },
            );

            {
                let mut shadow_pass =
                    shadow_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Shadow Render Pass"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &render_state.shadow_map.view,
                            depth_ops: Some(wgpu::Operations {
                                // Clear only on first entity, then load for subsequent
                                load: if is_first_shadow {
                                    wgpu::LoadOp::Clear(1.0)
                                } else {
                                    wgpu::LoadOp::Load
                                },
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });

                shadow_pass.set_pipeline(&render_state.shadow_pipeline.pipeline);
                shadow_pass.set_bind_group(0, &render_state.shadow_light_bind_group, &[]);
                shadow_pass.set_bind_group(1, &render_state.shadow_model_bind_group, &[]);

                // Draw the mesh
                if let Some(gpu_mesh) = render_state.get_mesh_for_source(&entity.mesh_source) {
                    shadow_pass.set_vertex_buffer(0, gpu_mesh.vertex_buffer.slice(..));
                    shadow_pass.set_index_buffer(
                        gpu_mesh.index_buffer.slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    shadow_pass.draw_indexed(0..gpu_mesh.num_indices, 0, 0..1);
                }
            }

            render_state
                .context
                .queue
                .submit(std::iter::once(shadow_encoder.finish()));

            is_first_shadow = false;
        }

        log::debug!("Shadow pass rendered {} entities", entities_to_render.len());
    }

    // Store the light view-projection matrix for potential use in PBR pass
    // (shadow sampling will be added in a future update)
    if let Some(mut state) = world.get_resource_mut::<AutoRenderState>() {
        state.shadow_light_view_proj = light_view_proj;
    }

    // Re-acquire render_state after the mutable borrow
    let Some(render_state) = world.get_resource::<AutoRenderState>() else {
        return;
    };

    // Get TAA jitter offset for sub-pixel sampling
    let jitter = render_state.post_process.get_taa_jitter();

    // Apply jitter to projection matrix for TAA
    let mut jittered_projection = projection;
    if render_state.post_process.is_taa_enabled() {
        #[allow(clippy::cast_precision_loss)] // dimensions fit in f32
        let width = render_state.context.surface_config.width as f32;
        #[allow(clippy::cast_precision_loss)] // dimensions fit in f32
        let height = render_state.context.surface_config.height as f32;
        apply_jitter_to_projection(&mut jittered_projection, jitter, width, height);
    }

    // Update PBR camera uniform with jittered projection
    let mut camera_uniform = PbrCameraUniform::new();
    camera_uniform.update(view_matrix, jittered_projection, camera_position);
    render_state.context.queue.write_buffer(
        &render_state.pbr_camera_buffer,
        0,
        bytemuck::cast_slice(&[camera_uniform]),
    );

    // Update lighting uniform
    render_state.context.queue.write_buffer(
        &render_state.lighting_buffer,
        0,
        bytemuck::cast_slice(&[lighting_uniform]),
    );

    // Update shadow data uniform for PBR shader using light's settings
    let shadow_data =
        ShadowDataUniform::from_components(light_view_proj, shadow_resolution, shadow_bias);
    render_state.context.queue.write_buffer(
        &render_state.shadow_data_buffer,
        0,
        bytemuck::cast_slice(&[shadow_data]),
    );

    // Update fog uniform from scene resource (or use default if not present)
    let fog_settings = world
        .get_resource::<FogSettings>()
        .copied()
        .unwrap_or_default();
    let fog_uniform = FogUniform::from(&fog_settings);
    render_state.context.queue.write_buffer(
        &render_state.fog_buffer,
        0,
        bytemuck::cast_slice(&[fog_uniform]),
    );

    // === SKYBOX PASS ===
    // Render skybox if present in scene (to HDR target)
    let mut is_first = true;
    if let Some(intensity) = skybox_intensity {
        // Update skybox uniform (use jittered projection for TAA consistency)
        let mut skybox_uniform = SkyboxUniform::new();
        skybox_uniform.update(
            view_matrix,
            jittered_projection,
            camera_position,
            intensity,
            false, // use procedural sky
        );
        render_state.context.queue.write_buffer(
            &render_state.skybox_uniform_buffer,
            0,
            bytemuck::cast_slice(&[skybox_uniform]),
        );

        // Render skybox to HDR target
        let mut encoder =
            render_state
                .context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Skybox Render Encoder"),
                });

        {
            let hdr_target = render_state.post_process.hdr_target();

            // First, clear the normal buffer separately since skybox pipeline doesn't output to it.
            // The skybox pipeline only outputs one color target (HDR color), so we need a separate
            // clear pass for the normal buffer to avoid pipeline/render-pass target mismatch.
            {
                let _clear_normal_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Clear Normal Buffer Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &hdr_target.normal_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.5,
                                g: 0.5,
                                b: 1.0,
                                a: 1.0, // neutral normal + roughness 1.0 = no SSR
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                // Pass ends immediately, just clearing
            }

            // Now render skybox to HDR color and depth
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Skybox Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &hdr_target.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.1,
                            g: 0.1,
                            b: 0.15,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &hdr_target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            render_pass.set_pipeline(&render_state.skybox_pipeline.pipeline);
            render_pass.set_bind_group(0, &render_state.skybox_uniform_bind_group, &[]);
            render_pass.set_bind_group(1, &render_state.skybox_texture_bind_group, &[]);
            render_pass.draw(0..3, 0..1); // Full-screen triangle
        }

        render_state
            .context
            .queue
            .submit(std::iter::once(encoder.finish()));

        is_first = false; // Skybox already cleared the screen
    }

    // === PBR PASS ===
    // Render each entity with separate command encoder
    //
    // Note: GPU-driven rendering is prepared but currently uses per-object rendering.
    // The GPU scene infrastructure (GpuScene, GpuCullingPipeline, PbrIndirectPipeline)
    // is available and can be enabled via `AutoRenderState::enable_gpu_rendering()`.
    // However, the full integration requires additional work on the sync/render pipeline.

    let Some(render_state) = world.get_resource::<AutoRenderState>() else {
        return;
    };

    for entity in &entities_to_render {
        // Calculate model matrix
        let model_matrix = Mat4::from_scale_rotation_translation(
            entity.transform.scale,
            entity.transform.rotation,
            entity.transform.position,
        );

        // Create PBR model uniform
        let model_uniform =
            PbrModelUniform::from_material(&entity.material).with_transform(model_matrix);

        render_state.context.queue.write_buffer(
            &render_state.pbr_model_buffer,
            0,
            bytemuck::cast_slice(&[model_uniform]),
        );

        let mut encoder =
            render_state
                .context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("PBR Render Encoder"),
                });

        {
            // Render to HDR target with MRT (color + normal buffer for SSR)
            let hdr_target = render_state.post_process.hdr_target();
            let (color_load, depth_load, normal_load) = if is_first {
                (
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.15,
                        a: 1.0,
                    }),
                    wgpu::LoadOp::Clear(1.0),
                    // Clear normal buffer: neutral normal (0.5, 0.5, 1.0) + roughness 1.0
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.5,
                        g: 0.5,
                        b: 1.0,
                        a: 1.0,
                    }),
                )
            } else {
                (wgpu::LoadOp::Load, wgpu::LoadOp::Load, wgpu::LoadOp::Load)
            };
            is_first = false;
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("PBR Render Pass"),
                color_attachments: &[
                    // Location 0: HDR color + reflection mask
                    Some(wgpu::RenderPassColorAttachment {
                        view: &hdr_target.view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: color_load,
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    }),
                    // Location 1: World-space normals + roughness (for SSR)
                    Some(wgpu::RenderPassColorAttachment {
                        view: &hdr_target.normal_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: normal_load,
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &hdr_target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: depth_load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Use PBR pipeline with all six bind groups
            render_pass.set_pipeline(&render_state.pbr_pipeline.pipeline);
            render_pass.set_bind_group(0, &render_state.pbr_camera_bind_group, &[]);
            render_pass.set_bind_group(1, &render_state.lighting_bind_group, &[]);
            render_pass.set_bind_group(2, &render_state.pbr_model_bind_group, &[]);
            render_pass.set_bind_group(3, &render_state.shadow_bind_group, &[]);

            // Use per-material texture bind group (or default if no textures)
            let material_key = (
                entity.material.base_color_texture.clone(),
                entity.material.metallic_roughness_texture.clone(),
                entity.material.normal_texture.clone(),
            );
            let material_bind_group = render_state
                .material_bind_group_cache
                .get(&material_key)
                .unwrap_or(&render_state.material_texture_bind_group);
            render_pass.set_bind_group(4, material_bind_group, &[]);

            // Full IBL bind group for environment reflections (BRDF LUT + irradiance + prefilter)
            render_pass.set_bind_group(5, &render_state.ibl_bind_group, &[]);

            // Fog bind group for atmospheric effects
            render_pass.set_bind_group(6, &render_state.fog_bind_group, &[]);

            // Get mesh for this entity
            if let Some(gpu_mesh) = render_state.get_mesh_for_source(&entity.mesh_source) {
                render_pass.set_vertex_buffer(0, gpu_mesh.vertex_buffer.slice(..));
                render_pass
                    .set_index_buffer(gpu_mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                render_pass.draw_indexed(0..gpu_mesh.num_indices, 0, 0..1);
            }
        }

        render_state
            .context
            .queue
            .submit(std::iter::once(encoder.finish()));
    }

    // Handle empty scene - clear the HDR target (including normal buffer for SSR)
    if entities_to_render.is_empty() && skybox_intensity.is_none() {
        let mut encoder =
            render_state
                .context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Auto-Render Clear Encoder"),
                });

        {
            let hdr_target = render_state.post_process.hdr_target();
            let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Auto-Render Clear Pass"),
                color_attachments: &[
                    // Location 0: HDR color
                    Some(wgpu::RenderPassColorAttachment {
                        view: &hdr_target.view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.1,
                                g: 0.1,
                                b: 0.15,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    }),
                    // Location 1: Normal buffer (clear to neutral normal + full roughness)
                    Some(wgpu::RenderPassColorAttachment {
                        view: &hdr_target.normal_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.5,
                                g: 0.5,
                                b: 1.0,
                                a: 1.0, // roughness 1.0 = no SSR
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &hdr_target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }

        render_state
            .context
            .queue
            .submit(std::iter::once(encoder.finish()));
    }

    // === POST-PROCESSING PASS ===
    // Apply SSR (if enabled), bloom and tonemapping from HDR target to swapchain

    // Get camera near/far from the scene camera
    let (near, far) = {
        let mut query = world.query::<&Camera>();
        query
            .iter(world)
            .next()
            .map_or((0.1, 1000.0), |camera| match &camera.projection {
                vibe_renderer::Projection::Perspective { near, far, .. }
                | vibe_renderer::Projection::Orthographic { near, far, .. } => (*near, *far),
            })
    };

    if let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() {
        // Clone Arc references to avoid borrow conflicts
        let device = render_state.context.device.clone();
        let queue = render_state.context.queue.clone();

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Post-Processing Encoder"),
        });

        // Build SSR camera uniform with matrices and near/far planes
        let ssr_camera = SsrCameraUniform::new(view_matrix, projection, camera_position, near, far);

        // Apply post-processing with SSR support using internal HDR target buffers
        // This method uses the HdrRenderTarget's depth_view and normal_view internally,
        // avoiding borrow conflicts that would arise from accessing them separately.
        render_state.post_process.apply_with_ssr_from_hdr_target(
            &device,
            &queue,
            &mut encoder,
            &view,
            &ssr_camera,
            None, // motion vectors (TODO: implement for TAA)
        );

        queue.submit(std::iter::once(encoder.finish()));
    }

    // === DEBUG OVERLAY PASS ===
    // Render debug text overlay if there are any lines to display
    let overlay_lines: Option<Vec<String>> = world
        .get_resource::<DebugOverlay>()
        .filter(|d| !d.lines.is_empty())
        .map(|d| d.lines.clone());

    if let Some(lines) = overlay_lines {
        if let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() {
            let device = render_state.context.device.clone();
            let queue = render_state.context.queue.clone();

            // Build draw list from debug overlay lines
            let mut draw_list = DrawList::new();
            let font_size = 16.0;
            let line_height = 20.0;
            let padding = 10.0;

            for (i, line) in lines.iter().enumerate() {
                #[allow(clippy::cast_precision_loss)] // i is small index
                let y = padding + (i as f32) * line_height;
                draw_list.text(
                    line.clone(),
                    Vec2::new(padding, y),
                    font_size,
                    vibe_ui::theme::Color::new(0.0, 0.0, 0.0, 1.0), // Black for contrast
                );
            }

            // Prepare text renderer (ensure scale factor is set for HiDPI)
            let scale_factor = render_state.scale_factor;
            render_state.text_renderer.set_scale_factor(scale_factor);
            render_state
                .text_renderer
                .prepare(&device, &queue, &draw_list);

            // Create render pass for overlay
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Debug Overlay Encoder"),
            });

            {
                let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Debug Overlay Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load, // Don't clear, just overlay
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                // Render text
                if let Err(e) = render_state.text_renderer.render(&mut render_pass) {
                    log::warn!("Failed to render debug overlay: {e:?}");
                }
            }

            queue.submit(std::iter::once(encoder.finish()));
        }
    }

    output.present();
}
