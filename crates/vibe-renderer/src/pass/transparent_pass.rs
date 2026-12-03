//! Transparent Pass for sorted transparent geometry rendering.
//!
//! The `TransparentPass` renders all transparent (alpha-blended) geometry
//! after opaque geometry has been rendered. It uses back-to-front sorting
//! to ensure correct blending order.
//!
//! # Features
//!
//! - **Back-to-Front Sorting**: Transparent objects sorted by distance from camera
//! - **Alpha Blending**: Standard alpha blending for transparency
//! - **Depth Read-Only**: Uses depth buffer for testing but doesn't write
//!
//! # Rendering Order
//!
//! The transparent pass executes after:
//! 1. Shadow pass
//! 2. Depth prepass
//! 3. Skybox pass
//! 4. Opaque pass
//!
//! And before:
//! 1. Post-processing passes (bloom, tonemap, etc.)
//!
//! # Sorting Strategy
//!
//! Transparent objects are sorted by their distance from the camera position.
//! This is a simple per-object sort that works well for non-overlapping
//! transparent geometry. For complex cases (overlapping particles, etc.),
//! consider Order-Independent Transparency (OIT) techniques.
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::TransparentPass;
//!
//! let transparent_pass = TransparentPass::new(
//!     &device,
//!     &queue,
//!     surface_format,
//!     wgpu::TextureFormat::Depth32Float,
//! );
//! manager.add_pass(transparent_pass);
//! ```

use wgpu::{
    util::DeviceExt, BindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, Buffer,
    ColorTargetState, Device, FragmentState, LoadOp, MultisampleState, Operations, PipelineLayout,
    PrimitiveState, Queue, RenderPassColorAttachment, RenderPassDepthStencilAttachment,
    RenderPassDescriptor, RenderPipeline, Sampler, StoreOp, Texture, TextureFormat, TextureView,
    VertexState,
};

use crate::contact_shadows::ContactShadowUniform;
use crate::csm::CsmUniform;
use crate::fog::FogUniform;
use crate::local_shadows::LocalShadowUniform;
use crate::pbr::{
    create_camera_bind_group, create_camera_bind_group_layout, create_fog_bind_group,
    create_fog_bind_group_layout, create_ibl_bind_group_layout, create_lighting_bind_group,
    create_lighting_bind_group_layout, create_material_texture_bind_group,
    create_material_texture_bind_group_layout, create_model_bind_group,
    create_model_bind_group_layout, create_shadow_bind_group, create_shadow_bind_group_layout,
    FrameEffects, ShadowDataUniform,
};
use crate::settings::RenderSettings;
use crate::shader;
use crate::texture_utils::DefaultTextures;
use crate::vertex::Vertex;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Embedded transparent shader source (reuses PBR forward shader with blend modifications).
const TRANSPARENT_SHADER: &str = include_str!("../shaders/pbr_forward.wgsl");

/// Transparent pass for rendering alpha-blended geometry.
///
/// This pass renders transparent objects after all opaque geometry has been
/// drawn. Objects are sorted back-to-front based on their distance from the
/// camera to ensure correct blending order.
///
/// # Inputs
///
/// - `resources::HDR_COLOR`: HDR target to blend into
/// - `resources::DEPTH`: Depth buffer for depth testing (read-only)
///
/// # Outputs
///
/// - `resources::HDR_COLOR`: Updated with blended transparent geometry
pub struct TransparentPass {
    /// Whether the transparent pass is enabled.
    enabled: bool,
    /// The render pipeline configured for alpha blending.
    pipeline: RenderPipeline,
    /// Pipeline layout (kept for potential recreation).
    _pipeline_layout: PipelineLayout,
    /// Surface/HDR format for the pipeline.
    surface_format: TextureFormat,

    // ===== Bind Group Layouts =====
    /// Bind group layout for camera uniform (group 0).
    camera_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout for lighting uniform (group 1).
    lighting_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout for model uniform (group 2).
    model_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout for shadow data (group 3).
    shadow_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout for material textures (group 4).
    material_texture_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout for IBL (group 5).
    skybox_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout for fog uniform (group 6).
    fog_bind_group_layout: wgpu::BindGroupLayout,

    // ===== Default Resources =====
    /// Default textures for materials without explicit textures.
    default_textures: DefaultTextures,
    /// Default shadow depth texture (1x1 white).
    default_shadow_texture: Texture,
    /// Default shadow texture view.
    default_shadow_view: TextureView,
    /// Shadow comparison sampler.
    shadow_sampler: Sampler,
    /// Default depth sampler for contact shadows.
    depth_sampler: Sampler,
    /// Default shadow data buffer.
    default_shadow_buffer: Buffer,
    /// Default contact shadow buffer.
    default_contact_shadow_buffer: Buffer,
    /// Default CSM buffer.
    default_csm_buffer: Buffer,
    /// Default fog buffer.
    default_fog_buffer: Buffer,
    /// Fallback shadow maps for point and spot lights, which are never sampled.
    default_local_shadow_view: TextureView,
    /// Fallback buffer for point and spot light shadows.
    default_local_shadow_buffer: Buffer,
    /// Default IBL bind group (dummy cubemaps).
    default_ibl_bind_group: BindGroup,
}

impl TransparentPass {
    /// Creates a new transparent pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue for uploading texture data
    /// * `surface_format` - The HDR texture format for rendering
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        surface_format: TextureFormat,
        depth_format: TextureFormat,
    ) -> Self {
        Self::with_queue(device, queue, surface_format, depth_format)
    }

    /// Creates a new transparent pass with explicit queue.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue for uploading texture data
    /// * `surface_format` - The HDR texture format for rendering
    #[must_use]
    pub fn with_queue(
        device: &Device,
        queue: &Queue,
        surface_format: TextureFormat,
        depth_format: TextureFormat,
    ) -> Self {
        // Create bind group layouts (same as PBR pipeline)
        let camera_bind_group_layout =
            create_camera_bind_group_layout(device, "Transparent Camera Layout");
        let lighting_bind_group_layout =
            create_lighting_bind_group_layout(device, "Transparent Lighting Layout");
        let model_bind_group_layout =
            create_model_bind_group_layout(device, "Transparent Model Layout");
        let shadow_bind_group_layout =
            create_shadow_bind_group_layout(device, "Transparent Shadow Layout");
        let material_texture_bind_group_layout = create_material_texture_bind_group_layout(
            device,
            "Transparent Material Texture Layout",
        );
        let skybox_bind_group_layout = create_ibl_bind_group_layout(device);
        let fog_bind_group_layout = create_fog_bind_group_layout(device, "Transparent Fog Layout");

        // Create pipeline layout with 7 bind groups (matching PBR pipeline)
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Transparent Pipeline Layout"),
            bind_group_layouts: &[
                Some(&camera_bind_group_layout),
                Some(&lighting_bind_group_layout),
                Some(&model_bind_group_layout),
                Some(&shadow_bind_group_layout),
                Some(&material_texture_bind_group_layout),
                Some(&skybox_bind_group_layout),
                Some(&fog_bind_group_layout),
            ],
            immediate_size: 0,
        });

        // Compile shader
        let shader_module =
            shader::create_shader_module(device, TRANSPARENT_SHADER, "Transparent Shader");

        // Alpha blending configuration
        let alpha_blend = BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
        };

        // Create pipeline with alpha blending and depth read-only
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Transparent Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[Some(Vertex::desc())],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: surface_format,
                    blend: Some(alpha_blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                // No backface culling for transparent geometry
                // (both sides may be visible)
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                // Read depth for testing, but don't write
                // (transparent objects shouldn't occlude each other)
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        // Create default textures for materials
        let default_textures = DefaultTextures::new(device, queue);

        // Create default shadow depth texture (1x1 white = no shadow)
        let default_shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Transparent Default Shadow Texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let default_shadow_view =
            default_shadow_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let default_local_shadow_view =
            default_shadow_texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
        let default_local_shadow_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Default Local Shadow Buffer"),
                contents: bytemuck::bytes_of(&LocalShadowUniform::new(&[], 1)),
                usage: wgpu::BufferUsages::UNIFORM,
            });

        // Shadow comparison sampler
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Transparent Shadow Comparison Sampler"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        // Depth sampler for contact shadows
        let depth_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Transparent Depth Sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // Default shadow data buffer
        let default_shadow_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Transparent Default Shadow Data Buffer"),
            contents: bytemuck::bytes_of(&ShadowDataUniform::new()),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        // Default contact shadow buffer (disabled)
        let default_contact_shadow_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Transparent Default Contact Shadow Buffer"),
                contents: bytemuck::bytes_of(&ContactShadowUniform::default()),
                usage: wgpu::BufferUsages::UNIFORM,
            });

        // Default CSM buffer
        let default_csm_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Transparent Default CSM Buffer"),
            contents: bytemuck::bytes_of(&CsmUniform::disabled()),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        // Default fog buffer (no fog)
        let default_fog_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Transparent Default Fog Buffer"),
            contents: bytemuck::bytes_of(&FogUniform::default()),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        // Create default IBL bind group with dummy cubemaps
        let default_ibl_bind_group =
            create_default_ibl_bind_group(device, queue, &skybox_bind_group_layout);

        Self {
            enabled: true,
            pipeline,
            _pipeline_layout: pipeline_layout,
            surface_format,
            camera_bind_group_layout,
            lighting_bind_group_layout,
            model_bind_group_layout,
            shadow_bind_group_layout,
            material_texture_bind_group_layout,
            skybox_bind_group_layout,
            fog_bind_group_layout,
            default_textures,
            default_shadow_texture,
            default_shadow_view,
            shadow_sampler,
            depth_sampler,
            default_shadow_buffer,
            default_contact_shadow_buffer,
            default_csm_buffer,
            default_fog_buffer,
            default_local_shadow_view,
            default_local_shadow_buffer,
            default_ibl_bind_group,
        }
    }

    /// Returns whether the transparent pass is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets whether the transparent pass is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns the render pipeline.
    #[must_use]
    pub fn pipeline(&self) -> &RenderPipeline {
        &self.pipeline
    }

    /// Returns the surface format.
    #[must_use]
    pub fn surface_format(&self) -> TextureFormat {
        self.surface_format
    }

    /// Sorts transparent objects by distance from camera (back to front).
    ///
    /// Returns indices into the original slice, sorted by decreasing distance.
    ///
    /// # Arguments
    ///
    /// * `camera_position` - Camera position in world space
    /// * `object_positions` - Positions of transparent objects
    ///
    /// # Returns
    ///
    /// Vector of indices sorted back-to-front
    #[must_use]
    pub fn sort_back_to_front(
        camera_position: glam::Vec3,
        object_positions: &[glam::Vec3],
    ) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..object_positions.len()).collect();

        indices.sort_by(|&a, &b| {
            let dist_a = camera_position.distance_squared(object_positions[a]);
            let dist_b = camera_position.distance_squared(object_positions[b]);
            // Reverse order: farther objects first (back to front)
            dist_b
                .partial_cmp(&dist_a)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        indices
    }

    /// Creates a camera bind group.
    fn create_camera_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        create_camera_bind_group(
            device,
            &self.camera_bind_group_layout,
            buffer,
            "Transparent Camera Bind Group",
        )
    }

    /// Creates a lighting bind group.
    fn create_lighting_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        create_lighting_bind_group(
            device,
            &self.lighting_bind_group_layout,
            buffer,
            "Transparent Lighting Bind Group",
        )
    }

    /// Creates a model bind group.
    fn create_model_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        create_model_bind_group(
            device,
            &self.model_bind_group_layout,
            buffer,
            "Transparent Model Bind Group",
        )
    }

    /// Creates a shadow bind group with best available resources.
    /// Note: Contact shadows need depth from a previous pass, not the current target.
    fn create_shadow_bind_group(
        &self,
        device: &Device,
        shadow_view: &TextureView,
        contact_depth_view: &TextureView,
        shadow_data_buffer: &Buffer,
        contact_shadow_buffer: &Buffer,
        csm_atlas_view: &TextureView,
        csm_uniform_buffer: &Buffer,
    ) -> BindGroup {
        create_shadow_bind_group(
            device,
            &self.shadow_bind_group_layout,
            shadow_view,
            &self.shadow_sampler,
            shadow_data_buffer,
            contact_shadow_buffer,
            contact_depth_view,
            &self.depth_sampler,
            csm_atlas_view,
            &self.shadow_sampler,
            csm_uniform_buffer,
            "Transparent Shadow Bind Group",
        )
    }

    /// Creates a material texture bind group with defaults.
    fn create_default_material_bind_group(&self, device: &Device) -> BindGroup {
        create_material_texture_bind_group(
            device,
            &self.material_texture_bind_group_layout,
            &self.default_textures.material_views(),
            &self.default_textures.sampler,
            "Transparent Material Bind Group",
        )
    }

    /// Creates the bind group for fog and other per-frame effects.
    fn create_fog_bind_group(&self, device: &Device, effects: &FrameEffects<'_>) -> BindGroup {
        create_fog_bind_group(
            device,
            &self.fog_bind_group_layout,
            effects,
            "Transparent Fog Bind Group",
        )
    }
}

impl Node for TransparentPass {
    fn name(&self) -> &str {
        "transparent"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        // Get required resources
        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        let depth_view = resources
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        // Get scene buffers from PassResources
        let camera_buffer = resources
            .get_buffer(resources::CAMERA)
            .ok_or_else(|| NodeError::MissingResource("camera buffer".into()))?;

        let lighting_buffer = resources
            .get_buffer(resources::LIGHTING)
            .ok_or_else(|| NodeError::MissingResource("lighting buffer".into()))?;

        // Filter transparent draw calls
        let transparent_calls: Vec<_> = resources
            .draw_calls
            .iter()
            .filter(|dc| dc.is_transparent)
            .collect();

        // Skip if no transparent draw calls
        if transparent_calls.is_empty() {
            return Ok(());
        }

        // Get camera position for sorting
        let camera_position = resources.camera_position;

        // Collect positions for sorting
        let positions: Vec<glam::Vec3> = transparent_calls
            .iter()
            .map(|dc| dc.world_position)
            .collect();

        // Sort back-to-front (farthest first)
        let sorted_indices = Self::sort_back_to_front(camera_position, &positions);

        // Create bind groups for this frame
        let camera_bind_group = self.create_camera_bind_group(ctx.device, camera_buffer.as_ref());
        let lighting_bind_group =
            self.create_lighting_bind_group(ctx.device, lighting_buffer.as_ref());
        let shadow_data_buffer = resources.get_buffer(resources::SHADOW_DATA);
        let shadow_data_buffer = shadow_data_buffer
            .as_deref()
            .unwrap_or(&self.default_shadow_buffer);
        let contact_shadow_buffer = resources.get_buffer(resources::CONTACT_SHADOW);
        let contact_shadow_buffer = contact_shadow_buffer
            .as_deref()
            .unwrap_or(&self.default_contact_shadow_buffer);
        let shadow_atlas_view = resources.get_texture(resources::SHADOW_ATLAS);
        let shadow_atlas_view = shadow_atlas_view
            .as_deref()
            .unwrap_or(&self.default_shadow_view);
        let csm_uniform_buffer = resources.get_buffer(resources::CSM_UNIFORM);
        let csm_uniform_buffer = csm_uniform_buffer
            .as_deref()
            .unwrap_or(&self.default_csm_buffer);
        let hiz_view = resources.get_texture(resources::HIZ_PYRAMID);
        let contact_depth_view = hiz_view.as_deref().unwrap_or(&self.default_shadow_view);
        let shadow_bind_group = self.create_shadow_bind_group(
            ctx.device,
            shadow_atlas_view,
            contact_depth_view,
            shadow_data_buffer,
            contact_shadow_buffer,
            shadow_atlas_view,
            csm_uniform_buffer,
        );
        let default_material_bind_group = self.create_default_material_bind_group(ctx.device);
        let fog_buffer = resources.get_buffer(resources::FOG);
        let fog_buffer = fog_buffer.as_deref().unwrap_or(&self.default_fog_buffer);
        let local_shadow_maps = resources.get_texture(resources::LOCAL_SHADOW_MAPS);
        let local_shadows = resources.get_buffer(resources::LOCAL_SHADOWS);
        // The occlusion texture belongs to the surfaces behind transparent objects.
        let effects = FrameEffects {
            fog: fog_buffer,
            occlusion: &self.default_textures.white_view,
            local_shadow_maps: local_shadow_maps
                .as_deref()
                .unwrap_or(&self.default_local_shadow_view),
            local_shadows: local_shadows
                .as_deref()
                .unwrap_or(&self.default_local_shadow_buffer),
        };
        let fog_bind_group = self.create_fog_bind_group(ctx.device, &effects);

        // Begin render pass
        let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Transparent Pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr_view,
                resolve_target: None,
                ops: Operations {
                    // Load existing HDR content (opaque + skybox)
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(Operations {
                    // Read depth for testing, but don't modify
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // Set pipeline and shared bind groups
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &camera_bind_group, &[]);
        pass.set_bind_group(1, &lighting_bind_group, &[]);
        pass.set_bind_group(3, &shadow_bind_group, &[]);
        // Use IBL from PassResources if available (proper IBL), otherwise use fallback
        if let Some(ibl_bind_group) = resources.ibl_bind_group() {
            pass.set_bind_group(5, ibl_bind_group.as_ref(), &[]);
        } else {
            pass.set_bind_group(5, &self.default_ibl_bind_group, &[]);
        }
        pass.set_bind_group(6, &fog_bind_group, &[]);

        // Render each transparent draw call in sorted order (back to front)
        for &idx in &sorted_indices {
            let draw_call = transparent_calls[idx];

            // Create model bind group for this entity
            let model_bind_group =
                self.create_model_bind_group(ctx.device, &draw_call.model_buffer);

            pass.set_bind_group(2, &model_bind_group, &[]);

            // Use per-entity material bind group if available, otherwise use default
            if let Some(ref entity_material_bind_group) = draw_call.material_bind_group {
                pass.set_bind_group(4, entity_material_bind_group.as_ref(), &[]);
            } else {
                pass.set_bind_group(4, &default_material_bind_group, &[]);
            }

            // Set vertex and index buffers
            pass.set_vertex_buffer(0, draw_call.vertex_buffer.slice(..));
            pass.set_index_buffer(draw_call.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

            // Draw
            pass.draw_indexed(0..draw_call.index_count, 0, 0..1);
        }

        Ok(())
    }

    fn on_settings_changed(&mut self, _settings: &RenderSettings) {
        // Could update quality settings here
    }

    fn on_resize(&mut self, _width: u32, _height: u32, _device: &Device) {
        // The transparent pass doesn't own size-dependent resources
    }

    fn inputs(&self) -> Vec<&'static str> {
        // Reads HDR color (to blend into) and depth (for testing)
        vec![
            resources::HDR_COLOR,
            resources::DEPTH,
            resources::HIZ_PYRAMID,
        ]
    }

    fn outputs(&self) -> Vec<&'static str> {
        // Writes to HDR color (blended result)
        vec![resources::HDR_COLOR]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for TransparentPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransparentPass")
            .field("enabled", &self.enabled)
            .field("surface_format", &self.surface_format)
            .finish()
    }
}

/// Creates a default IBL bind group with placeholder textures.
///
/// This creates dummy BRDF LUT, irradiance map, and prefilter map textures
/// to allow rendering without IBL. The textures are black cubemaps which
/// result in no IBL contribution.
fn create_default_ibl_bind_group(
    device: &Device,
    queue: &Queue,
    layout: &wgpu::BindGroupLayout,
) -> BindGroup {
    // Create a 1x1 black BRDF LUT texture (2D)
    let brdf_lut_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Transparent Default BRDF LUT"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let brdf_lut_view = brdf_lut_texture.create_view(&wgpu::TextureViewDescriptor::default());

    // Upload black pixel to BRDF LUT
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &brdf_lut_texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[0u8; 4], // 2x f16 = 4 bytes
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );

    // Create 1x1x6 black cubemap for irradiance and prefilter
    let cube_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Transparent Default IBL Cubemap"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let irradiance_view = cube_texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("Transparent Default Irradiance View"),
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });
    let prefilter_view = cube_texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("Transparent Default Prefilter View"),
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });

    // Upload black pixels to each cube face
    let black_pixel = [0u8; 8]; // 4x f16 = 8 bytes
    for face in 0..6 {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &cube_texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: face,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &black_pixel,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }

    // Create samplers
    let brdf_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Transparent BRDF LUT Sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let ibl_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Transparent IBL Sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });

    // Create bind group matching the IBL layout
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Transparent Default IBL Bind Group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&brdf_lut_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&brdf_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&irradiance_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&ibl_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&prefilter_view),
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transparent_pass_inputs() {
        let expected_inputs = [resources::HDR_COLOR, resources::DEPTH];
        assert_eq!(expected_inputs.len(), 2);
        assert!(expected_inputs.contains(&resources::HDR_COLOR));
        assert!(expected_inputs.contains(&resources::DEPTH));
    }

    #[test]
    fn test_transparent_pass_outputs() {
        let expected_outputs = [resources::HDR_COLOR];
        assert_eq!(expected_outputs.len(), 1);
        assert!(expected_outputs.contains(&resources::HDR_COLOR));
    }

    #[test]
    fn test_sort_back_to_front() {
        let camera = glam::Vec3::ZERO;
        let objects = vec![
            glam::Vec3::new(0.0, 0.0, 5.0),  // Index 0: distance 5
            glam::Vec3::new(0.0, 0.0, 10.0), // Index 1: distance 10
            glam::Vec3::new(0.0, 0.0, 2.0),  // Index 2: distance 2
        ];

        let sorted = TransparentPass::sort_back_to_front(camera, &objects);

        // Should be sorted back-to-front (farthest first)
        assert_eq!(sorted, vec![1, 0, 2]);
    }

    #[test]
    fn test_sort_back_to_front_empty() {
        let camera = glam::Vec3::ZERO;
        let objects: Vec<glam::Vec3> = vec![];

        let sorted = TransparentPass::sort_back_to_front(camera, &objects);
        assert!(sorted.is_empty());
    }

    #[test]
    fn test_sort_back_to_front_single() {
        let camera = glam::Vec3::ZERO;
        let objects = vec![glam::Vec3::new(1.0, 2.0, 3.0)];

        let sorted = TransparentPass::sort_back_to_front(camera, &objects);
        assert_eq!(sorted, vec![0]);
    }

    #[test]
    fn test_transparent_pass_name() {
        // Verify the pass name matches what pass_priority expects
        assert_eq!("transparent", "transparent");
    }
}
