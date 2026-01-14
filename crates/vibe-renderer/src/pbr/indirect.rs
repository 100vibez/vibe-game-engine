//! PBR indirect (GPU-driven) rendering pipeline.
//!
//! This module implements physically-based rendering using indirect draw calls
//! with storage buffers for GPU-driven rendering of many objects efficiently.

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, ColorTargetState, Device, FragmentState, MultisampleState,
    PrimitiveState, RenderPipeline, Sampler, TextureFormat, TextureView, VertexState,
};

use crate::{shader, vertex::Vertex};

use super::bindings;
use super::forward::PbrPipeline;

/// Embedded PBR indirect rendering shader source.
///
/// This shader is used for GPU-driven rendering with storage buffers
/// for object transforms, materials, and visibility indices.
pub const PBR_INDIRECT_SHADER: &str = include_str!("../shaders/pbr_indirect.wgsl");

/// PBR indirect (GPU-driven) rendering pipeline.
///
/// This pipeline implements physically-based rendering using indirect draw calls
/// with storage buffers for object transforms and materials. It enables efficient
/// GPU-driven rendering where:
/// - Object transforms are read from a storage buffer
/// - Materials are read from a storage buffer
/// - Visible object indices come from a GPU culling pass
///
/// # Architecture
///
/// Instead of using per-object uniform buffers, this pipeline reads all data from
/// storage buffers using the instance index to look up transforms and materials.
/// This enables rendering thousands of objects with a single draw call.
///
/// # Bind Groups
///
/// - Group 0: Camera uniform buffer
/// - Group 1: Lighting uniform buffer
/// - Group 2: Reserved (unused in indirect mode)
/// - Group 3: Shadow data
/// - Group 4: Material textures (fallback textures)
/// - Group 5: IBL textures
/// - Group 6: Fog uniform buffer
/// - Group 7: GPU Scene storage buffers (objects, metadata, materials, visible_indices)
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::{PbrIndirectPipeline, GpuScene};
///
/// // Create the indirect pipeline
/// let indirect_pipeline = PbrIndirectPipeline::new(
///     &device,
///     surface_format,
///     Some(wgpu::TextureFormat::Depth32Float),
/// );
///
/// // Create scene storage bind group
/// let scene_bind_group = indirect_pipeline.create_scene_bind_group(
///     &device,
///     gpu_scene.object_data_buffer(),
///     gpu_scene.object_metadata_buffer(),
///     gpu_scene.material_buffer(),
///     culling_pipeline.visible_indices_buffer(),
/// );
///
/// // Render using indirect draw
/// render_pass.set_pipeline(&indirect_pipeline.pipeline);
/// // ... set bind groups 0-6 ...
/// render_pass.set_bind_group(7, &scene_bind_group, &[]);
/// render_pass.draw_indexed_indirect(&indirect_buffer, 0);
/// ```
pub struct PbrIndirectPipeline {
    /// The compiled render pipeline.
    pub pipeline: RenderPipeline,
    /// Bind group layout for camera uniform (group 0).
    pub camera_bind_group_layout: BindGroupLayout,
    /// Bind group layout for lighting uniform (group 1).
    pub lighting_bind_group_layout: BindGroupLayout,
    /// Bind group layout for model uniform (group 2) - unused but needed for compatibility.
    pub model_bind_group_layout: BindGroupLayout,
    /// Bind group layout for shadow data (group 3).
    pub shadow_bind_group_layout: BindGroupLayout,
    /// Bind group layout for material textures (group 4).
    pub material_texture_bind_group_layout: BindGroupLayout,
    /// Bind group layout for IBL textures (group 5).
    pub ibl_bind_group_layout: BindGroupLayout,
    /// Bind group layout for fog uniform (group 6).
    pub fog_bind_group_layout: BindGroupLayout,
    /// Bind group layout for GPU scene storage buffers (group 7).
    pub scene_bind_group_layout: BindGroupLayout,
}

impl PbrIndirectPipeline {
    /// Creates a new PBR indirect rendering pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `surface_format` - The texture format of the render target
    /// * `depth_format` - Optional depth buffer format
    ///
    /// # Returns
    ///
    /// A configured PBR indirect pipeline ready for GPU-driven rendering.
    pub fn new(
        device: &Device,
        surface_format: TextureFormat,
        depth_format: Option<TextureFormat>,
    ) -> Self {
        // Group 0: Camera uniform
        let camera_bind_group_layout = bindings::create_camera_bind_group_layout(
            device,
            "PBR Indirect Camera Bind Group Layout",
        );

        // Group 1: Lighting uniform
        let lighting_bind_group_layout = bindings::create_lighting_bind_group_layout(
            device,
            "PBR Indirect Lighting Bind Group Layout",
        );

        // Group 2: Model uniform (unused but needed for layout compatibility)
        let model_bind_group_layout = bindings::create_empty_bind_group_layout(
            device,
            "PBR Indirect Model Bind Group Layout (Reserved)",
        );

        // Group 3: Shadow data
        let shadow_bind_group_layout = bindings::create_shadow_bind_group_layout(
            device,
            "PBR Indirect Shadow Bind Group Layout",
        );

        // Group 4: Material textures
        let material_texture_bind_group_layout =
            bindings::create_material_texture_bind_group_layout(
                device,
                "PBR Indirect Material Texture Bind Group Layout",
            );

        // Group 5: IBL textures
        let ibl_bind_group_layout = PbrPipeline::create_ibl_bind_group_layout(device);

        // Group 6: Fog uniform
        let fog_bind_group_layout =
            bindings::create_fog_bind_group_layout(device, "PBR Indirect Fog Bind Group Layout");

        // Group 7: GPU Scene storage buffers
        let scene_bind_group_layout = bindings::create_scene_storage_bind_group_layout(device);

        // Create pipeline layout with 8 bind groups
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PBR Indirect Pipeline Layout"),
            bind_group_layouts: &[
                &camera_bind_group_layout,
                &lighting_bind_group_layout,
                &model_bind_group_layout,
                &shadow_bind_group_layout,
                &material_texture_bind_group_layout,
                &ibl_bind_group_layout,
                &fog_bind_group_layout,
                &scene_bind_group_layout,
            ],
            immediate_size: 0,
        });

        // Compile the PBR indirect shader
        let shader_module =
            shader::create_shader_module(device, PBR_INDIRECT_SHADER, "PBR Indirect Shader");

        // Configure depth stencil state
        let depth_stencil = depth_format.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        // Create the render pipeline
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PBR Indirect Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil,
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            camera_bind_group_layout,
            lighting_bind_group_layout,
            model_bind_group_layout,
            shadow_bind_group_layout,
            material_texture_bind_group_layout,
            ibl_bind_group_layout,
            fog_bind_group_layout,
            scene_bind_group_layout,
        }
    }

    /// Creates a scene bind group for GPU-driven rendering.
    ///
    /// This bind group connects the GPU scene storage buffers to the shader.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `object_data_buffer` - Buffer containing ObjectData (transforms)
    /// * `object_metadata_buffer` - Buffer containing ObjectMetadata
    /// * `material_buffer` - Buffer containing MaterialData
    /// * `visible_indices_buffer` - Buffer containing visible object indices from culling
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 7 during rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let scene_bind_group = indirect_pipeline.create_scene_bind_group(
    ///     &device,
    ///     &gpu_scene.object_data_buffer(),
    ///     &gpu_scene.object_metadata_buffer(),
    ///     &gpu_scene.material_buffer(),
    ///     &culling_pipeline.visible_indices_buffer(),
    /// );
    /// ```
    pub fn create_scene_bind_group(
        &self,
        device: &Device,
        object_data_buffer: &Buffer,
        object_metadata_buffer: &Buffer,
        material_buffer: &Buffer,
        visible_indices_buffer: &Buffer,
    ) -> BindGroup {
        bindings::create_scene_storage_bind_group(
            device,
            &self.scene_bind_group_layout,
            object_data_buffer,
            object_metadata_buffer,
            material_buffer,
            visible_indices_buffer,
        )
    }

    /// Creates a camera bind group for the given buffer.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `buffer` - Buffer containing camera uniform data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 0 during rendering.
    pub fn create_camera_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        bindings::create_camera_bind_group(
            device,
            &self.camera_bind_group_layout,
            buffer,
            "PBR Indirect Camera Bind Group",
        )
    }

    /// Creates a lighting bind group for the given buffer.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `buffer` - Buffer containing lighting uniform data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 1 during rendering.
    pub fn create_lighting_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        bindings::create_lighting_bind_group(
            device,
            &self.lighting_bind_group_layout,
            buffer,
            "PBR Indirect Lighting Bind Group",
        )
    }

    /// Creates an empty bind group for the reserved model slot (group 2).
    ///
    /// In indirect rendering mode, per-object data comes from storage buffers,
    /// so group 2 is unused. This creates an empty bind group for compatibility.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    ///
    /// # Returns
    ///
    /// An empty bind group for group 2.
    pub fn create_empty_model_bind_group(&self, device: &Device) -> BindGroup {
        bindings::create_empty_bind_group(
            device,
            &self.model_bind_group_layout,
            "PBR Indirect Empty Model Bind Group",
        )
    }

    /// Creates a shadow bind group.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `shadow_texture_view` - View of the legacy shadow map depth texture
    /// * `shadow_sampler` - Comparison sampler for PCF shadow sampling
    /// * `shadow_data_buffer` - Buffer containing shadow data uniform
    /// * `contact_shadow_buffer` - Buffer containing contact shadow uniform
    /// * `depth_texture_view` - View of the scene depth texture
    /// * `depth_sampler` - Filtering sampler for depth texture sampling
    /// * `csm_atlas_view` - View of the CSM atlas depth texture (4 cascades in 2x2 layout)
    /// * `csm_sampler` - Comparison sampler for CSM shadow sampling
    /// * `csm_uniform_buffer` - Buffer containing `CsmUniform` data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 3 during rendering.
    #[allow(clippy::too_many_arguments)]
    pub fn create_shadow_bind_group(
        &self,
        device: &Device,
        shadow_texture_view: &TextureView,
        shadow_sampler: &Sampler,
        shadow_data_buffer: &Buffer,
        contact_shadow_buffer: &Buffer,
        depth_texture_view: &TextureView,
        depth_sampler: &Sampler,
        csm_atlas_view: &TextureView,
        csm_sampler: &Sampler,
        csm_uniform_buffer: &Buffer,
    ) -> BindGroup {
        bindings::create_shadow_bind_group(
            device,
            &self.shadow_bind_group_layout,
            shadow_texture_view,
            shadow_sampler,
            shadow_data_buffer,
            contact_shadow_buffer,
            depth_texture_view,
            depth_sampler,
            csm_atlas_view,
            csm_sampler,
            csm_uniform_buffer,
            "PBR Indirect Shadow Bind Group",
        )
    }

    /// Creates a material texture bind group.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `base_color_view` - Base color texture view
    /// * `metallic_roughness_view` - Metallic-roughness texture view
    /// * `normal_view` - Normal map texture view
    /// * `sampler` - Texture sampler
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 4 during rendering.
    pub fn create_material_texture_bind_group(
        &self,
        device: &Device,
        base_color_view: &TextureView,
        metallic_roughness_view: &TextureView,
        normal_view: &TextureView,
        sampler: &Sampler,
    ) -> BindGroup {
        bindings::create_material_texture_bind_group(
            device,
            &self.material_texture_bind_group_layout,
            base_color_view,
            metallic_roughness_view,
            normal_view,
            sampler,
            "PBR Indirect Material Texture Bind Group",
        )
    }

    /// Creates a fog bind group.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `buffer` - Buffer containing fog uniform data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 6 during rendering.
    pub fn create_fog_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        bindings::create_fog_bind_group(
            device,
            &self.fog_bind_group_layout,
            buffer,
            "PBR Indirect Fog Bind Group",
        )
    }

    /// Returns a reference to the IBL bind group layout.
    ///
    /// This can be used to create IBL bind groups compatible with this pipeline.
    #[inline]
    pub fn ibl_bind_group_layout(&self) -> &BindGroupLayout {
        &self.ibl_bind_group_layout
    }

    /// Returns a reference to the scene bind group layout.
    ///
    /// This can be used to create scene bind groups compatible with this pipeline.
    #[inline]
    pub fn scene_bind_group_layout(&self) -> &BindGroupLayout {
        &self.scene_bind_group_layout
    }
}

/// Helper for issuing indirect draw calls with the PBR indirect pipeline.
///
/// This struct provides convenience methods for rendering with GPU-driven
/// indirect draw calls.
pub struct IndirectDrawCommand {
    /// Index count for the draw call.
    pub index_count: u32,
    /// Instance count (number of visible objects).
    pub instance_count: u32,
    /// First index in the index buffer.
    pub first_index: u32,
    /// Base vertex offset.
    pub base_vertex: i32,
    /// First instance (usually 0).
    pub first_instance: u32,
}

impl IndirectDrawCommand {
    /// Creates a new indirect draw command.
    ///
    /// # Arguments
    ///
    /// * `index_count` - Number of indices to draw
    /// * `instance_count` - Number of instances (visible objects)
    /// * `first_index` - Starting index in the index buffer
    /// * `base_vertex` - Base vertex offset
    #[must_use]
    pub fn new(index_count: u32, instance_count: u32, first_index: u32, base_vertex: i32) -> Self {
        Self {
            index_count,
            instance_count,
            first_index,
            base_vertex,
            first_instance: 0,
        }
    }

    /// Converts to bytes for GPU buffer upload.
    #[must_use]
    pub fn as_bytes(&self) -> [u8; 20] {
        let mut bytes = [0u8; 20];
        bytes[0..4].copy_from_slice(&self.index_count.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.instance_count.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.first_index.to_le_bytes());
        bytes[12..16].copy_from_slice(&self.base_vertex.to_le_bytes());
        bytes[16..20].copy_from_slice(&self.first_instance.to_le_bytes());
        bytes
    }
}
