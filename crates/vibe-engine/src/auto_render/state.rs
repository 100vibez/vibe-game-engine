//! Auto-render state management.
//!
//! Contains the `AutoRenderState` resource for GPU rendering.

use bevy_ecs::prelude::*;
use glam::Mat4;
use std::collections::HashMap;
use vibe_renderer::{
    culling::{CullingConfig, GpuCullingPipeline},
    post_process::PostProcessPipeline,
    scene::{GpuScene, ObjectId},
    shadow::{ShadowMap, ShadowPipeline},
    skybox::{CubeMapTexture, SkyboxPipeline},
    BrdfLut, GpuMesh, IrradianceMap, Material, MeshSource, PbrIndirectPipeline, PbrPipeline,
    PrefilterMap, PrimitiveType, RenderContext, UnlitPipeline,
};
use vibe_ui::render::text::TextRenderer;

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
    pub shadow_light_view_proj: Mat4,
    /// Shadow data buffer for PBR shader
    pub shadow_data_buffer: wgpu::Buffer,
    /// Contact shadow uniform buffer for PBR shader
    pub contact_shadow_buffer: wgpu::Buffer,
    /// Depth sampler for contact shadow ray marching
    pub depth_sampler: wgpu::Sampler,
    /// Shadow bind group (group 3)
    pub shadow_bind_group: wgpu::BindGroup,
    /// Material texture bind group (group 4)
    pub material_texture_bind_group: wgpu::BindGroup,
    /// Default textures
    pub default_white_texture: wgpu::Texture,
    pub default_white_view: wgpu::TextureView,
    pub default_normal_texture: wgpu::Texture,
    pub default_normal_view: wgpu::TextureView,
    pub default_mr_texture: wgpu::Texture,
    pub default_mr_view: wgpu::TextureView,
    pub material_sampler: wgpu::Sampler,
    // Fallback unlit pipeline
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
    /// Texture cache
    pub texture_cache: HashMap<String, (wgpu::Texture, wgpu::TextureView)>,
    /// Material bind group cache
    #[allow(clippy::type_complexity)]
    pub material_bind_group_cache:
        HashMap<(Option<String>, Option<String>, Option<String>), wgpu::BindGroup>,
    // Skybox resources
    pub skybox_pipeline: SkyboxPipeline,
    pub skybox_uniform_buffer: wgpu::Buffer,
    pub skybox_uniform_bind_group: wgpu::BindGroup,
    pub skybox_default_cube_map: CubeMapTexture,
    pub skybox_texture_bind_group: wgpu::BindGroup,
    // IBL resources
    pub brdf_lut: BrdfLut,
    pub irradiance_map: IrradianceMap,
    pub prefilter_map: PrefilterMap,
    pub ibl_bind_group: wgpu::BindGroup,
    // Fog resources
    pub fog_buffer: wgpu::Buffer,
    pub fog_bind_group: wgpu::BindGroup,
    // Post-processing
    pub post_process: PostProcessPipeline,
    // Debug overlay
    pub text_renderer: TextRenderer,
    pub scale_factor: f32,
    // GPU-Driven Rendering (Optional)
    pub gpu_scene: Option<GpuScene>,
    pub culling_pipeline: Option<GpuCullingPipeline>,
    pub pbr_indirect_pipeline: Option<PbrIndirectPipeline>,
    pub indirect_scene_bind_group: Option<wgpu::BindGroup>,
    pub indirect_empty_model_bind_group: Option<wgpu::BindGroup>,
    pub entity_to_object: HashMap<Entity, ObjectId>,
    pub use_gpu_rendering: bool,
}

impl AutoRenderState {
    /// Enables GPU-driven rendering with indirect draw calls.
    ///
    /// # Example
    ///
    /// ```ignore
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

        let gpu_scene = GpuScene::new(device);
        let culling_config = CullingConfig::default();
        let culling_pipeline = GpuCullingPipeline::new(device, culling_config);
        let pbr_indirect_pipeline =
            PbrIndirectPipeline::new(device, hdr_format, Some(depth_format));
        let empty_model_bind_group = pbr_indirect_pipeline.create_empty_model_bind_group(device);

        self.gpu_scene = Some(gpu_scene);
        self.culling_pipeline = Some(culling_pipeline);
        self.pbr_indirect_pipeline = Some(pbr_indirect_pipeline);
        self.indirect_empty_model_bind_group = Some(empty_model_bind_group);
        self.use_gpu_rendering = true;

        log::info!("GPU-driven rendering enabled");
    }

    /// Disables GPU-driven rendering.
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

    /// Resizes the depth texture and post-processing pipeline.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.depth_texture =
            super::gpu_init::create_depth_texture(&self.context.device, width, height);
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
                PrimitiveType::Capsule { .. } | PrimitiveType::Cylinder { .. } => None,
            },
            MeshSource::Asset(_) => None,
        }
    }

    /// Loads a texture from a file path and caches it.
    pub fn load_texture(&mut self, path: &str, is_srgb: bool) -> Option<&wgpu::TextureView> {
        use vibe_assets::TextureLoader;

        if self.texture_cache.contains_key(path) {
            return self.texture_cache.get(path).map(|(_, view)| view);
        }

        let texture_data = match TextureLoader::load_from_file(path) {
            Ok(tex) => tex,
            Err(e) => {
                log::warn!("Failed to load texture '{path}': {e}");
                return None;
            }
        };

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

        self.texture_cache
            .insert(path.to_string(), (gpu_texture, view));
        self.texture_cache.get(path).map(|(_, view)| view)
    }

    /// Gets or creates a material texture bind group.
    pub fn get_or_create_material_bind_group(&mut self, material: &Material) -> &wgpu::BindGroup {
        let key = (
            material.base_color_texture.clone(),
            material.metallic_roughness_texture.clone(),
            material.normal_texture.clone(),
        );

        if self.material_bind_group_cache.contains_key(&key) {
            return self
                .material_bind_group_cache
                .get(&key)
                .expect("key exists after contains_key check");
        }

        // Load textures first
        if let Some(ref path) = material.base_color_texture {
            self.load_texture(path, true);
        }
        if let Some(ref path) = material.metallic_roughness_texture {
            self.load_texture(path, false);
        }
        if let Some(ref path) = material.normal_texture {
            self.load_texture(path, false);
        }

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

        let bind_group = self.pbr_pipeline.create_material_texture_bind_group(
            &self.context.device,
            base_color_view,
            mr_view,
            normal_view,
            &self.material_sampler,
        );

        self.material_bind_group_cache
            .insert(key.clone(), bind_group);
        self.material_bind_group_cache
            .get(&key)
            .expect("key exists after insert")
    }
}
