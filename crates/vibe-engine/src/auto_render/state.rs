//! Auto-render state and core state management.
//!
//! This module contains the `AutoRenderState` resource and its core methods
//! for managing GPU resources and render state.

use bevy_ecs::prelude::*;
use glam::Mat4;
use std::collections::HashMap;
use vibe_assets::TextureLoader;
use vibe_renderer::{
    culling::{CullingConfig, GpuCullingPipeline},
    scene::{GpuScene, ObjectId},
    settings::RenderSettings,
    BrdfLut, GpuMesh, IrradianceMap, Material, MeshSource, PbrIndirectPipeline, PbrPipeline,
    PostProcessPipeline, PrefilterMap, PrimitiveType, RenderContext, ShadowMap, ShadowPipeline,
    SkyboxPipeline, UnlitPipeline,
};
use vibe_ui::render::text::TextRenderer;

use super::gpu_init::create_depth_texture;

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
    // CSM (Cascaded Shadow Maps) resources
    /// CSM atlas texture (placeholder for cascaded shadows)
    pub csm_atlas_texture: wgpu::Texture,
    /// CSM atlas texture view
    pub csm_atlas_view: wgpu::TextureView,
    /// CSM comparison sampler for PCF filtering
    pub csm_sampler: wgpu::Sampler,
    /// CSM uniform buffer
    pub csm_uniform_buffer: wgpu::Buffer,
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
    /// Material bind group cache: (base_color_path, mr_path, normal_path) -> bind group
    pub material_bind_group_cache:
        HashMap<(Option<String>, Option<String>, Option<String>), wgpu::BindGroup>,
    // Skybox resources
    pub skybox_pipeline: SkyboxPipeline,
    pub skybox_uniform_buffer: wgpu::Buffer,
    pub skybox_uniform_bind_group: wgpu::BindGroup,
    /// Default cube map for procedural skybox (must be kept alive for bind group to be valid)
    pub skybox_default_cube_map: vibe_renderer::skybox::CubeMapTexture,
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

    /// Mapping from ECS Entity to GPU scene ObjectId.
    /// Used to track which entities have been added to the GPU scene.
    pub entity_to_object: HashMap<Entity, ObjectId>,

    /// Whether to use GPU-driven rendering path.
    /// When true, render_frame() uses render_scene_indirect() instead of per-object draws.
    /// Note: Currently disabled; per-object rendering is used instead.
    pub use_gpu_rendering: bool,
}

impl AutoRenderState {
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

    /// Gets the GPU mesh for a given mesh source.
    pub fn get_mesh_for_source(&self, source: &MeshSource) -> Option<&GpuMesh> {
        match source {
            MeshSource::Primitive(prim) => match prim {
                PrimitiveType::Cube => Some(&self.cube_mesh),
                PrimitiveType::Plane => Some(&self.plane_mesh),
                PrimitiveType::Sphere { .. } => Some(&self.sphere_mesh),
                PrimitiveType::Capsule { .. } => None, // Not yet supported
                PrimitiveType::Cylinder { .. } => None, // Not yet supported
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
                log::warn!("Failed to load texture '{}': {}", path, e);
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
            return self
                .material_bind_group_cache
                .get(&key)
                .expect("checked above");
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
            .map(|(_, view)| view)
            .unwrap_or(&self.default_white_view);

        let mr_view = material
            .metallic_roughness_texture
            .as_ref()
            .and_then(|p| self.texture_cache.get(p))
            .map(|(_, view)| view)
            .unwrap_or(&self.default_mr_view);

        let normal_view = material
            .normal_texture
            .as_ref()
            .and_then(|p| self.texture_cache.get(p))
            .map(|(_, view)| view)
            .unwrap_or(&self.default_normal_view);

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
        self.material_bind_group_cache
            .get(&key)
            .expect("just inserted")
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
