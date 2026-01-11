//! Render state using PassManager-based rendering.
//!
//! This module provides `RenderState`, a slim resource that manages GPU context
//! and orchestrates rendering through vibe-renderer's PassManager.

use bevy_ecs::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use vibe_assets::TextureLoader;
use vibe_renderer::{
    create_default_pipeline, create_material_texture_bind_group,
    create_material_texture_bind_group_layout,
    pass::{PassManager, PassResources},
    settings::{AntiAliasingMode, RenderSettings},
    texture_utils::DefaultTextures,
    GpuMesh, HdrRenderTarget, IblManager, Material, MeshData, MeshSource, PrimitiveType,
    RenderContext,
};
use vibe_ui::render::text::TextRenderer;
use wgpu::TextureView;

/// Holds primitive GPU meshes (cube, sphere, plane).
pub struct PrimitiveMeshes {
    pub cube: GpuMesh,
    pub sphere: GpuMesh,
    pub plane: GpuMesh,
}

impl PrimitiveMeshes {
    /// Creates primitive meshes on the GPU.
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            cube: GpuMesh::from_mesh_data(device, &MeshData::cube()),
            sphere: GpuMesh::from_mesh_data(device, &MeshData::sphere_default()),
            plane: GpuMesh::from_mesh_data(device, &MeshData::plane()),
        }
    }

    /// Gets the GPU mesh for a given primitive type.
    pub fn get(&self, primitive: &PrimitiveType) -> Option<&GpuMesh> {
        match primitive {
            PrimitiveType::Cube => Some(&self.cube),
            PrimitiveType::Plane => Some(&self.plane),
            PrimitiveType::Sphere { .. } => Some(&self.sphere),
            PrimitiveType::Capsule { .. } => None, // Not yet supported
            PrimitiveType::Cylinder { .. } => None, // Not yet supported
        }
    }
}

/// Material cache key for bind group lookups.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct MaterialKey {
    pub base_color_texture: Option<String>,
    pub metallic_roughness_texture: Option<String>,
    pub normal_texture: Option<String>,
}

impl From<&Material> for MaterialKey {
    fn from(material: &Material) -> Self {
        Self {
            base_color_texture: material.base_color_texture.clone(),
            metallic_roughness_texture: material.metallic_roughness_texture.clone(),
            normal_texture: material.normal_texture.clone(),
        }
    }
}

/// Render state resource using PassManager for orchestration.
///
/// This is a slim wrapper around GPU resources that delegates actual rendering
/// to vibe-renderer's PassManager. It replaces the monolithic AutoRenderState.
#[derive(Resource)]
pub struct RenderState {
    /// Core GPU context (device, queue, surface config).
    pub context: RenderContext,

    /// PassManager for orchestrating render passes.
    pub pass_manager: PassManager,

    /// IBL manager for image-based lighting.
    pub ibl_manager: IblManager,

    /// Main depth texture.
    pub depth_texture: wgpu::Texture,
    /// Main depth texture view.
    pub depth_view: wgpu::TextureView,

    /// HDR render target for post-processing.
    pub hdr_target: HdrRenderTarget,

    /// Cached primitive meshes (cube, sphere, plane).
    pub primitive_meshes: PrimitiveMeshes,

    /// Default fallback textures.
    pub default_textures: DefaultTextures,

    /// Cached loaded textures: path -> (texture, view).
    pub texture_cache: HashMap<String, (wgpu::Texture, wgpu::TextureView)>,

    /// Cached material bind groups.
    pub material_bind_group_cache: HashMap<MaterialKey, wgpu::BindGroup>,

    /// Material bind group layout (group 4) for creating material bind groups.
    pub material_bind_group_layout: wgpu::BindGroupLayout,

    /// Text renderer for debug overlay.
    pub text_renderer: TextRenderer,

    /// Current render settings.
    pub settings: RenderSettings,

    /// Frame counter.
    frame_index: u64,
}

impl RenderState {
    /// Creates a new render state from a window.
    pub fn new(window: &winit::window::Window) -> Result<Self, String> {
        let context = pollster::block_on(RenderContext::new(window))
            .map_err(|e| format!("Failed to create render context: {}", e))?;

        let width = context.surface_config.width;
        let height = context.surface_config.height;
        let surface_format = context.surface_format();

        // Create default render settings
        let settings = RenderSettings::default();

        // Create PassManager with default pipeline and IBL manager
        let (pass_manager, ibl_manager) = create_default_pipeline(
            &context.device,
            &context.queue,
            &settings,
            surface_format,
            width,
            height,
        );

        // Create depth texture
        let (depth_texture, depth_view) = create_depth_texture(&context.device, width, height);

        // Create HDR render target
        let hdr_target = HdrRenderTarget::new(&context.device, width, height);

        // Create primitive meshes
        let primitive_meshes = PrimitiveMeshes::new(&context.device);

        // Create default textures
        let default_textures = DefaultTextures::new(&context.device, &context.queue);

        // Create material bind group layout for material texture bind groups
        let material_bind_group_layout = create_material_texture_bind_group_layout(
            &context.device,
            "Material Texture Bind Group Layout",
        );

        // Create text renderer for debug overlay
        let mut text_renderer = TextRenderer::new(&context.device, &context.queue, surface_format);
        text_renderer.set_screen_size(width, height);

        log::info!(
            "RenderState initialized with PassManager ({}x{})",
            width,
            height
        );

        Ok(Self {
            context,
            pass_manager,
            ibl_manager,
            depth_texture,
            depth_view,
            hdr_target,
            primitive_meshes,
            default_textures,
            texture_cache: HashMap::new(),
            material_bind_group_cache: HashMap::new(),
            material_bind_group_layout,
            text_renderer,
            settings,
            frame_index: 0,
        })
    }

    /// Resizes render targets when window size changes.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        // Resize depth texture
        let (depth_texture, depth_view) = create_depth_texture(&self.context.device, width, height);
        self.depth_texture = depth_texture;
        self.depth_view = depth_view;

        // Resize HDR target
        self.hdr_target = HdrRenderTarget::new(&self.context.device, width, height);

        // Notify passes of resize
        self.pass_manager
            .on_resize(width, height, &self.context.device);

        // Update text renderer
        self.text_renderer.set_screen_size(width, height);

        log::debug!("RenderState resized to {}x{}", width, height);
    }

    /// Returns the current surface dimensions.
    pub fn dimensions(&self) -> (u32, u32) {
        (
            self.context.surface_config.width,
            self.context.surface_config.height,
        )
    }

    /// Returns the aspect ratio.
    pub fn aspect_ratio(&self) -> f32 {
        self.context.surface_config.width as f32 / self.context.surface_config.height as f32
    }

    /// Gets the GPU mesh for a given mesh source.
    pub fn get_mesh_for_source(&self, source: &MeshSource) -> Option<&GpuMesh> {
        match source {
            MeshSource::Primitive(prim) => self.primitive_meshes.get(prim),
            MeshSource::Asset(_) => None, // Not yet supported
        }
    }

    /// Loads a texture from a file path and caches it.
    pub fn load_texture(&mut self, path: &str, is_srgb: bool) -> Option<&TextureView> {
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

    /// Updates render settings and notifies passes.
    pub fn update_settings(&mut self, settings: RenderSettings) {
        self.settings = settings.clone();
        self.pass_manager.on_settings_changed(&settings);
    }

    /// Prepares PassResources for the current frame.
    ///
    /// This method creates GPU buffers from the extracted scene data and
    /// adds them to the PassResources for use by render passes.
    /// It also creates material bind groups for entities with custom textures.
    pub fn prepare_resources(
        &mut self,
        surface_view: &wgpu::TextureView,
        scene_data: &super::extraction::ExtractedSceneData,
        delta_time: f32,
    ) -> PassResources {
        use super::extraction::{
            calculate_shadow_settings, create_camera_buffer, create_lighting_buffer,
            create_shadow_buffer, create_skybox_buffer,
        };
        use glam::Vec4;
        use std::sync::Arc;
        use vibe_renderer::pass::{resources, DrawCall};
        use vibe_renderer::ModelUniformPbr;
        use wgpu::util::DeviceExt;

        let (width, height) = self.dimensions();

        let mut pass_resources = PassResources {
            target_size: (width, height),
            frame_index: self.frame_index,
            delta_time,
            surface_format: self.context.surface_format(),
            ..Default::default()
        };

        // Set core views
        pass_resources.surface_view = Some(Arc::new(surface_view.clone()));
        pass_resources.depth_view = Some(Arc::new(self.depth_view.clone()));
        pass_resources.hdr_view = Some(Arc::new(self.hdr_target.view.clone()));

        // Add texture views to named textures for passes that need them
        pass_resources
            .textures
            .borrow_mut()
            .insert("hdr".to_string(), Arc::new(self.hdr_target.view.clone()));
        pass_resources
            .textures
            .borrow_mut()
            .insert("depth".to_string(), Arc::new(self.depth_view.clone()));

        // Create scene data buffers
        let camera_buffer = create_camera_buffer(&self.context.device, &scene_data.camera);
        let lighting_buffer = create_lighting_buffer(&self.context.device, &scene_data.lighting);
        let shadow_buffer = create_shadow_buffer(&self.context.device, &scene_data.lights);

        // Calculate and set light view-projection matrix for shadow pass
        let (light_view_proj, _shadow_bias, _shadow_resolution) =
            calculate_shadow_settings(&scene_data.lights);
        pass_resources.set_light_view_proj(light_view_proj);

        // Create skybox buffer (use procedural sky with intensity from scene or default)
        let skybox_intensity = scene_data.skybox_intensity.unwrap_or(1.0);
        let skybox_buffer = create_skybox_buffer(
            &self.context.device,
            &scene_data.camera,
            skybox_intensity,
            false, // use_texture = false (procedural sky for now)
        );

        // Add scene buffers to PassResources
        pass_resources.add_buffer(resources::CAMERA, Arc::new(camera_buffer));
        pass_resources.add_buffer(resources::LIGHTING, Arc::new(lighting_buffer));
        pass_resources.add_buffer(resources::SHADOW_DATA, Arc::new(shadow_buffer));
        pass_resources.add_buffer(resources::SKYBOX, Arc::new(skybox_buffer));

        // Set IBL bind group for PBR rendering
        pass_resources.set_ibl_bind_group(self.ibl_manager.bind_group_arc());

        // Create draw calls for each entity with a valid mesh
        let mut draw_calls = Vec::new();
        for entity in &scene_data.entities {
            // Look up the mesh for this entity and clone the data we need
            // (clone Arcs before mutable borrow for material bind group)
            let mesh_data = self.get_mesh_for_source(&entity.mesh_source).map(|m| {
                (
                    Arc::clone(&m.vertex_buffer),
                    Arc::clone(&m.index_buffer),
                    m.num_indices,
                )
            });

            let Some((vertex_buffer, index_buffer, index_count)) = mesh_data else {
                continue;
            };

            // Create model uniform for this entity
            let model = entity.transform.to_matrix();
            let base_color = Vec4::new(
                entity.material.base_color.x,
                entity.material.base_color.y,
                entity.material.base_color.z,
                1.0,
            );

            let model_uniform = ModelUniformPbr::from_components(
                model,
                base_color,
                entity.material.metallic,
                entity.material.roughness,
                entity.material.emissive,
                entity.material.emissive_intensity,
            );

            // Create model buffer
            let model_buffer =
                self.context
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Model Uniform Buffer"),
                        contents: bytemuck::bytes_of(&model_uniform),
                        usage: wgpu::BufferUsages::UNIFORM,
                    });

            // Get or create material bind group if the entity has textures
            let material_bind_group = self.get_or_create_material_bind_group(&entity.material);

            // Create draw call
            if let Some(bind_group) = material_bind_group {
                draw_calls.push(DrawCall::with_material(
                    vertex_buffer,
                    index_buffer,
                    index_count,
                    Arc::new(model_buffer),
                    bind_group,
                ));
            } else {
                draw_calls.push(DrawCall::new(
                    vertex_buffer,
                    index_buffer,
                    index_count,
                    Arc::new(model_buffer),
                ));
            }
        }
        pass_resources.set_draw_calls(draw_calls);

        pass_resources
    }

    /// Gets or creates a material bind group for the given material.
    ///
    /// Returns `Some(Arc<BindGroup>)` if the material has any textures specified,
    /// or `None` if the material uses only default textures (no custom textures).
    fn get_or_create_material_bind_group(
        &mut self,
        material: &Material,
    ) -> Option<Arc<wgpu::BindGroup>> {
        // Check if material has any textures
        let has_textures = material.base_color_texture.is_some()
            || material.metallic_roughness_texture.is_some()
            || material.normal_texture.is_some();

        if !has_textures {
            // No custom textures, OpaquePass will use default material bind group
            return None;
        }

        // Load textures first (need mutable self), then use defaults as fallback.
        // We load all textures first to avoid borrow checker issues.
        if let Some(path) = &material.base_color_texture {
            self.load_texture(path, true);
        }
        if let Some(path) = &material.metallic_roughness_texture {
            self.load_texture(path, false);
        }
        if let Some(path) = &material.normal_texture {
            self.load_texture(path, false);
        }

        // Now get references to the loaded textures or defaults
        let base_color_view = material
            .base_color_texture
            .as_ref()
            .and_then(|path| self.texture_cache.get(path))
            .map(|(_, view)| view)
            .unwrap_or(&self.default_textures.white_view);

        let metallic_roughness_view = material
            .metallic_roughness_texture
            .as_ref()
            .and_then(|path| self.texture_cache.get(path))
            .map(|(_, view)| view)
            .unwrap_or(&self.default_textures.metallic_roughness_view);

        let normal_view = material
            .normal_texture
            .as_ref()
            .and_then(|path| self.texture_cache.get(path))
            .map(|(_, view)| view)
            .unwrap_or(&self.default_textures.normal_view);

        // Create the bind group
        let bind_group = create_material_texture_bind_group(
            &self.context.device,
            &self.material_bind_group_layout,
            base_color_view,
            metallic_roughness_view,
            normal_view,
            &self.default_textures.sampler,
            "Entity Material Bind Group",
        );

        Some(Arc::new(bind_group))
    }

    /// Increments the frame counter.
    pub fn next_frame(&mut self) {
        self.frame_index = self.frame_index.wrapping_add(1);
    }

    /// Returns the current frame index.
    pub fn frame_index(&self) -> u64 {
        self.frame_index
    }

    // ===== Anti-Aliasing Convenience Methods =====

    /// Returns true if TAA is enabled.
    pub fn is_taa_enabled(&self) -> bool {
        matches!(self.settings.anti_aliasing, AntiAliasingMode::TAA)
    }

    /// Returns true if FXAA is enabled.
    pub fn is_fxaa_enabled(&self) -> bool {
        matches!(self.settings.anti_aliasing, AntiAliasingMode::FXAA)
    }

    /// Enables or disables TAA.
    ///
    /// When TAA is enabled, FXAA is automatically disabled.
    /// When TAA is disabled, falls back to Off (use `set_fxaa_enabled` to enable FXAA).
    pub fn set_taa_enabled(&mut self, enabled: bool) {
        let new_mode = if enabled {
            AntiAliasingMode::TAA
        } else {
            AntiAliasingMode::Off
        };
        self.settings.anti_aliasing = new_mode;
        self.pass_manager.on_settings_changed(&self.settings);
    }

    /// Enables or disables FXAA.
    ///
    /// When FXAA is enabled, TAA is automatically disabled.
    /// When FXAA is disabled, falls back to Off.
    pub fn set_fxaa_enabled(&mut self, enabled: bool) {
        let new_mode = if enabled {
            AntiAliasingMode::FXAA
        } else {
            AntiAliasingMode::Off
        };
        self.settings.anti_aliasing = new_mode;
        self.pass_manager.on_settings_changed(&self.settings);
    }

    /// Sets the anti-aliasing mode directly.
    pub fn set_anti_aliasing(&mut self, mode: AntiAliasingMode) {
        self.settings.anti_aliasing = mode;
        self.pass_manager.on_settings_changed(&self.settings);
    }

    /// Returns the current anti-aliasing mode.
    pub fn anti_aliasing(&self) -> AntiAliasingMode {
        self.settings.anti_aliasing.clone()
    }
}

/// Creates a depth texture and view for the given dimensions.
fn create_depth_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Render Depth Texture"),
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
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}
