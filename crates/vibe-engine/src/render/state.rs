//! Render state for render graph-driven rendering.
//!
//! This module provides `RenderState`, a slim resource that manages GPU context
//! and orchestrates rendering through vibe-renderer's render graph executor.

use bevy_ecs::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use vibe_assets::TextureLoader;
use vibe_renderer::{
    create_material_texture_bind_group, create_material_texture_bind_group_layout,
    graph::{GraphExecuteError, GraphExecutor, GraphImports},
    pass::PassResources,
    settings::{AntiAliasingMode, RenderSettings},
    ssr::SsrSettings,
    texture_utils::DefaultTextures,
    ForwardPlusBuilder, GpuMesh, HdrRenderTarget, IblManager, Material, MeshData, MeshSource,
    PipelineBuilder, PipelineResources, PrimitiveType, QualityTier, RenderContext,
    RenderPipelineConfig, RenderWorldData,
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

#[allow(dead_code)]
struct GraphPipelineState {
    executor: GraphExecutor,
    resources: PipelineResources,
    frame_resources: Arc<Mutex<PassResources>>,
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

/// Render state resource using the render graph executor.
///
/// This is a slim wrapper around GPU resources that delegates actual rendering
/// to vibe-renderer's render graph. It replaces the monolithic AutoRenderState.
#[derive(Resource)]
pub struct RenderState {
    /// Core GPU context (device, queue, surface config).
    pub context: RenderContext,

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
    /// Pipeline configuration used to build the render graph.
    pub pipeline_config: RenderPipelineConfig,
    /// Render graph pipeline state (executor + handles).
    graph_pipeline: GraphPipelineState,

    /// Frame counter.
    frame_index: u64,

    /// Previous frame's view matrix (for temporal effects).
    prev_view: glam::Mat4,
    /// Previous frame's view-projection matrix (unjittered, for motion vectors).
    prev_view_proj: glam::Mat4,
    /// TAA frame index for jitter pattern (wraps after sequence length).
    taa_frame_index: u32,
    /// Whether the last frame had shadow-casting lights while shadows were disabled.
    shadow_mismatch: bool,
}

impl RenderState {
    /// Creates a new render state from a window.
    pub fn new(
        window: &winit::window::Window,
        pipeline_config: RenderPipelineConfig,
    ) -> Result<Self, String> {
        let context = pollster::block_on(RenderContext::new(window))
            .map_err(|e| format!("Failed to create render context: {}", e))?;
        Self::from_context(context, pipeline_config)
    }

    /// Creates a new render state from an existing render context.
    pub fn from_context(
        context: RenderContext,
        pipeline_config: RenderPipelineConfig,
    ) -> Result<Self, String> {
        let pipeline_config = pipeline_config.normalized();
        let width = context.surface_config.width;
        let height = context.surface_config.height;
        let surface_format = context.surface_format();

        // Create render settings from pipeline configuration.
        let settings = settings_from_pipeline_config(&pipeline_config);

        let ibl_manager = IblManager::new(&context.device, &context.queue);

        let graph_pipeline = build_graph_pipeline(
            &context.device,
            &context.queue,
            &pipeline_config,
            width,
            height,
            surface_format,
        )
        .map_err(|err| {
            log::warn!("Graph pipeline build failed: {}", err);
            err
        })?;

        let (target_width, target_height) =
            scaled_dimensions(width, height, pipeline_config.output.scale);

        // Create depth texture
        let (depth_texture, depth_view) = create_depth_texture(
            &context.device,
            target_width,
            target_height,
            pipeline_config.output.depth_format,
        );

        // Create HDR render target
        let hdr_target = HdrRenderTarget::new(&context.device, target_width, target_height);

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
            "RenderState initialized with RenderGraph ({}x{})",
            width,
            height
        );

        Ok(Self {
            context,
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
            pipeline_config,
            graph_pipeline,
            frame_index: 0,
            prev_view: glam::Mat4::IDENTITY,
            prev_view_proj: glam::Mat4::IDENTITY,
            taa_frame_index: 0,
            shadow_mismatch: false,
        })
    }

    /// Resizes render targets when window size changes.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        let (target_width, target_height) =
            scaled_dimensions(width, height, self.pipeline_config.output.scale);

        // Resize depth texture
        let (depth_texture, depth_view) = create_depth_texture(
            &self.context.device,
            target_width,
            target_height,
            self.pipeline_config.output.depth_format,
        );
        self.depth_texture = depth_texture;
        self.depth_view = depth_view;

        // Resize HDR target
        self.hdr_target = HdrRenderTarget::new(&self.context.device, target_width, target_height);

        match build_graph_pipeline(
            &self.context.device,
            &self.context.queue,
            &self.pipeline_config,
            width,
            height,
            self.context.surface_format(),
        ) {
            Ok(pipeline) => {
                self.graph_pipeline = pipeline;
            }
            Err(err) => {
                log::warn!("Graph pipeline rebuild failed: {}", err);
            }
        }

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

    /// Updates render settings.
    pub fn update_settings(&mut self, settings: RenderSettings) {
        self.settings = settings;
    }

    /// Updates the pipeline configuration and returns whether a rebuild is needed.
    pub fn update_pipeline_config(&mut self, config: RenderPipelineConfig) -> bool {
        let config = config.normalized();
        if self.pipeline_config == config {
            return false;
        }

        self.pipeline_config = config;
        true
    }

    /// Rebuilds the render graph from the current pipeline configuration.
    pub fn rebuild_pipeline(&mut self) {
        let settings = settings_from_pipeline_config(&self.pipeline_config);
        let (surface_width, surface_height) = self.dimensions();
        let (width, height) = scaled_dimensions(
            surface_width,
            surface_height,
            self.pipeline_config.output.scale,
        );
        let surface_format = self.context.surface_format();

        let (depth_texture, depth_view) = create_depth_texture(
            &self.context.device,
            width,
            height,
            self.pipeline_config.output.depth_format,
        );
        self.depth_texture = depth_texture;
        self.depth_view = depth_view;
        self.hdr_target = HdrRenderTarget::new(&self.context.device, width, height);
        self.ibl_manager = IblManager::new(&self.context.device, &self.context.queue);
        self.settings = settings;

        match build_graph_pipeline(
            &self.context.device,
            &self.context.queue,
            &self.pipeline_config,
            width,
            height,
            surface_format,
        ) {
            Ok(pipeline) => {
                self.graph_pipeline = pipeline;
            }
            Err(err) => {
                log::warn!("Graph pipeline rebuild failed: {}", err);
            }
        }
    }

    /// Prepares PassResources for the current frame.
    ///
    /// This method creates GPU buffers from the extracted scene data and
    /// adds them to the PassResources for use by render passes.
    /// It also creates material bind groups for entities with custom textures.
    pub(crate) fn prepare_resources(
        &mut self,
        surface_view: &wgpu::TextureView,
        scene_data: &super::extraction::ExtractedSceneData,
        delta_time: f32,
    ) -> PassResources {
        use super::extraction::{
            calculate_shadow_settings, create_camera_buffer, create_contact_shadow_buffer,
            create_lighting_buffer, create_shadow_buffer, create_skybox_buffer,
            find_shadow_casting_light, CameraData,
        };
        use glam::Vec4;
        use std::sync::Arc;
        use vibe_renderer::pass::{resources, DrawCall};
        use vibe_renderer::ModelUniformPbr;
        use vibe_renderer::{apply_jitter_to_projection, get_jitter_offset};
        use wgpu::util::DeviceExt;

        let (surface_width, surface_height) = self.dimensions();
        let (width, height) = scaled_dimensions(
            surface_width,
            surface_height,
            self.pipeline_config.output.scale,
        );

        let mut pass_resources = PassResources {
            target_size: (width, height),
            frame_index: self.frame_index,
            delta_time,
            surface_format: self.context.surface_format(),
            ..Default::default()
        };
        pass_resources.settings = self.settings.clone();

        // Set core views
        pass_resources.surface_view = Some(Arc::new(surface_view.clone()));
        pass_resources.depth_view = Some(Arc::new(self.depth_view.clone()));
        pass_resources.hdr_view = Some(Arc::new(self.hdr_target.view.clone()));

        // Add texture views to named textures for passes that need them
        pass_resources.textures.borrow_mut().insert(
            resources::HDR_COLOR.to_string(),
            Arc::new(self.hdr_target.view.clone()),
        );
        pass_resources.textures.borrow_mut().insert(
            resources::DEPTH.to_string(),
            Arc::new(self.depth_view.clone()),
        );

        // Warn only when the mismatch starts, not on every frame it lasts.
        let shadow_mismatch = !self.settings.shadows.enabled
            && scene_data
                .lights
                .directional
                .iter()
                .any(|light| light.cast_shadows);
        let mismatch_started = shadow_mismatch && !self.shadow_mismatch;
        self.shadow_mismatch = shadow_mismatch;
        if mismatch_started {
            log::warn!(
                "Shadow-casting lights are present, but shadows are disabled in the pipeline config"
            );
        }

        // Create scene data buffers
        let mut camera_for_buffer = CameraData {
            view: scene_data.camera.view,
            projection: scene_data.camera.projection,
            position: scene_data.camera.position,
            near: scene_data.camera.near,
            far: scene_data.camera.far,
        };
        if self.settings.anti_aliasing == AntiAliasingMode::TAA {
            const TAA_SEQUENCE_LENGTH: u32 = 16;
            let jitter_px = get_jitter_offset(self.taa_frame_index, TAA_SEQUENCE_LENGTH);
            apply_jitter_to_projection(
                &mut camera_for_buffer.projection,
                jitter_px,
                width as f32,
                height as f32,
            );
            let jitter_ndc = [
                2.0 * jitter_px[0] / width as f32,
                2.0 * jitter_px[1] / height as f32,
            ];
            pass_resources.set_taa_jitter(jitter_ndc, self.taa_frame_index);
        }

        let camera_buffer = create_camera_buffer(&self.context.device, &camera_for_buffer);
        let lighting_buffer = create_lighting_buffer(&self.context.device, &scene_data.lighting);
        let shadow_buffer = create_shadow_buffer(
            &self.context.device,
            &scene_data.lights,
            self.settings.shadows.enabled,
        );
        let contact_shadow_buffer =
            create_contact_shadow_buffer(&self.context.device, &self.settings.shadows);

        // Calculate and set light view-projection matrix for shadow pass
        let (light_view_proj, _shadow_bias, _shadow_resolution) =
            calculate_shadow_settings(&scene_data.lights);
        pass_resources.set_light_view_proj(light_view_proj);
        pass_resources.set_camera_position(scene_data.camera.position);
        pass_resources.set_camera_matrices(
            scene_data.camera.view,
            camera_for_buffer.projection,
            scene_data.camera.near,
            scene_data.camera.far,
        );
        pass_resources.set_camera_projection_unjittered(scene_data.camera.projection);

        // Set camera history for motion vector generation
        pass_resources.set_prev_camera_matrices(self.prev_view, self.prev_view_proj);

        let shadow_light_direction = find_shadow_casting_light(&scene_data.lights)
            .map(|light| -light.direction.normalize_or_zero());
        pass_resources.set_shadow_light_direction(shadow_light_direction);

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
        pass_resources.add_buffer(resources::CONTACT_SHADOW, Arc::new(contact_shadow_buffer));
        pass_resources.add_buffer(resources::SKYBOX, Arc::new(skybox_buffer));

        // Set IBL bind group for PBR rendering
        pass_resources.set_ibl_bind_group(self.ibl_manager.bind_group_arc());
        pass_resources.ibl_prefilter_view =
            Some(Arc::new(self.ibl_manager.prefilter_map().view.clone()));
        pass_resources.ibl_prefilter_sampler =
            Some(Arc::new(self.ibl_manager.prefilter_map().sampler.clone()));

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

        // Store current frame's camera matrices for next frame's motion vectors
        // This needs to be the unjittered view-projection
        let current_view_proj = scene_data.camera.projection * scene_data.camera.view;
        self.prev_view = scene_data.camera.view;
        self.prev_view_proj = current_view_proj;

        // Increment TAA frame index for next frame's jitter pattern
        if self.settings.anti_aliasing == AntiAliasingMode::TAA {
            // Halton sequence typically uses 8 or 16 samples
            const TAA_SEQUENCE_LENGTH: u32 = 16;
            self.taa_frame_index = (self.taa_frame_index + 1) % TAA_SEQUENCE_LENGTH;
        }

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

    pub(crate) fn render_graph_frame(
        &mut self,
        output_view: &wgpu::TextureView,
        scene_data: &super::extraction::ExtractedSceneData,
        delta_time: f32,
    ) -> Result<(), GraphExecuteError> {
        let prepared = self.prepare_resources(output_view, scene_data, delta_time);
        {
            let mut frame_resources = self
                .graph_pipeline
                .frame_resources
                .lock()
                .expect("graph frame resources lock poisoned");
            sync_graph_frame_resources(&mut frame_resources, &prepared);
        }

        let mut textures = HashMap::new();
        textures.insert(
            self.graph_pipeline.resources.output,
            Arc::new(output_view.clone()),
        );
        textures.insert(
            self.graph_pipeline.resources.hdr,
            Arc::new(self.hdr_target.view.clone()),
        );
        textures.insert(
            self.graph_pipeline.resources.depth,
            Arc::new(self.depth_view.clone()),
        );
        let buffers = HashMap::new();
        let imports = GraphImports::new(&textures, &buffers);

        self.graph_pipeline.executor.execute_with_imports(
            &self.context.device,
            &self.context.queue,
            &imports,
        )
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
    }

    /// Sets the anti-aliasing mode directly.
    pub fn set_anti_aliasing(&mut self, mode: AntiAliasingMode) {
        self.settings.anti_aliasing = mode;
    }

    /// Returns the current anti-aliasing mode.
    pub fn anti_aliasing(&self) -> AntiAliasingMode {
        self.settings.anti_aliasing.clone()
    }
}

fn build_graph_pipeline(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    config: &RenderPipelineConfig,
    width: u32,
    height: u32,
    surface_format: wgpu::TextureFormat,
) -> Result<GraphPipelineState, String> {
    let builder = ForwardPlusBuilder::default();
    let world = RenderWorldData {
        frame_index: 0,
        target_size: (width, height),
        surface_format,
    };

    let pipeline = builder
        .build(device, queue, config, &world)
        .map_err(|err| err.to_string())?;

    Ok(GraphPipelineState {
        executor: GraphExecutor::new(pipeline.graph),
        resources: pipeline.resources,
        frame_resources: pipeline.frame_resources,
    })
}

fn sync_graph_frame_resources(target: &mut PassResources, source: &PassResources) {
    target.target_size = source.target_size;
    target.frame_index = source.frame_index;
    target.delta_time = source.delta_time;
    target.surface_format = source.surface_format;
    target.draw_calls = source.draw_calls.clone();
    target.light_view_proj = source.light_view_proj;
    target.camera_view = source.camera_view;
    target.camera_projection = source.camera_projection;
    target.camera_projection_unjittered = source.camera_projection_unjittered;
    target.camera_near = source.camera_near;
    target.camera_far = source.camera_far;
    target.shadow_light_direction = source.shadow_light_direction;
    target.camera_position = source.camera_position;
    target.ibl_bind_group = source.ibl_bind_group.clone();
    target.ibl_prefilter_view = source.ibl_prefilter_view.clone();
    target.ibl_prefilter_sampler = source.ibl_prefilter_sampler.clone();
    target.settings = source.settings.clone();
    target.buffers = std::cell::RefCell::new(source.buffers.borrow().clone());
    target.surface_view = None;
    target.depth_view = None;
    target.hdr_view = None;
    target.textures.borrow_mut().clear();

    // Copy camera history for motion vectors
    target.prev_view = source.prev_view;
    target.prev_view_proj = source.prev_view_proj;
    target.jitter_offset = source.jitter_offset;
    target.taa_frame_index = source.taa_frame_index;
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn scaled_dimensions(surface_width: u32, surface_height: u32, scale: f32) -> (u32, u32) {
    let clamped = scale.max(0.0);
    (
        ((surface_width as f32) * clamped).round().max(1.0) as u32,
        ((surface_height as f32) * clamped).round().max(1.0) as u32,
    )
}

/// Creates a depth texture and view for the given dimensions.
fn create_depth_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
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
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn settings_from_pipeline_config(config: &RenderPipelineConfig) -> RenderSettings {
    let mut settings = RenderSettings::default();

    settings.shadows.enabled = config.features.shadows;
    settings.post_processing.ambient_occlusion.enabled = config.features.ssao;
    settings.post_processing.bloom.enabled = config.features.bloom;
    settings.debug_mode = config.debug.mode;
    settings.debug_hiz_mip = config.debug.hiz_mip;

    if config.features.taa {
        settings.anti_aliasing = AntiAliasingMode::TAA;
    } else if config.features.fxaa {
        settings.anti_aliasing = AntiAliasingMode::FXAA;
    } else {
        settings.anti_aliasing = AntiAliasingMode::Off;
    }

    let mut ssr_settings = match config.quality.ssr {
        QualityTier::Low => SsrSettings::low(),
        QualityTier::Medium => SsrSettings::medium(),
        QualityTier::High => SsrSettings::high(),
        QualityTier::Ultra => SsrSettings::ultra(),
    };
    ssr_settings.enabled = config.features.ssr;
    ssr_settings.debug_mode = config.debug.ssr_debug_mode;
    ssr_settings.jitter_enabled = config.features.taa;
    settings.effects.ssr = ssr_settings;

    if let Ok(mode) = std::env::var("VIBE_DEBUG_MODE") {
        settings.debug_mode = match mode.to_ascii_lowercase().as_str() {
            "shadow_cascades" => Some(vibe_renderer::settings::DebugVisualization::ShadowCascades),
            "shadow_atlas" => Some(vibe_renderer::settings::DebugVisualization::ShadowAtlas),
            "hiz" => Some(vibe_renderer::settings::DebugVisualization::HiZ),
            "depth" => Some(vibe_renderer::settings::DebugVisualization::Depth),
            "overdraw" => Some(vibe_renderer::settings::DebugVisualization::Overdraw),
            _ => settings.debug_mode,
        };
    }
    if let Ok(mip) = std::env::var("VIBE_DEBUG_HIZ_MIP") {
        if let Ok(mip) = mip.parse::<u32>() {
            settings.debug_hiz_mip = mip;
        }
    }

    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_from_pipeline_config_applies_feature_flags() {
        let mut config = RenderPipelineConfig::default();
        config.features.shadows = false;
        config.features.ssao = false;
        config.features.ssr = false;
        config.features.bloom = false;
        config.features.taa = false;
        config.features.fxaa = true;

        let settings = settings_from_pipeline_config(&config);

        assert!(!settings.shadows.enabled);
        assert!(!settings.post_processing.ambient_occlusion.enabled);
        assert!(!settings.effects.ssr.enabled);
        assert!(!settings.post_processing.bloom.enabled);
        assert_eq!(settings.anti_aliasing, AntiAliasingMode::FXAA);
    }

    #[test]
    fn settings_from_pipeline_config_prefers_taa_over_fxaa() {
        let mut config = RenderPipelineConfig::default();
        config.features.taa = true;
        config.features.fxaa = true;

        let settings = settings_from_pipeline_config(&config);

        assert_eq!(settings.anti_aliasing, AntiAliasingMode::TAA);
    }
}
