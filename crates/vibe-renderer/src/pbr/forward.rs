//! PBR forward rendering pipeline.
//!
//! This module implements physically-based rendering using a traditional forward
//! rendering approach with per-object uniform buffers.

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, ColorTargetState, Device, FragmentState, MultisampleState,
    PrimitiveState, RenderPipeline, Sampler, TextureFormat, TextureView, VertexState,
};

use crate::{shader, vertex::Vertex};

use super::bindings;

/// Embedded PBR forward shader source.
pub const PBR_FORWARD_SHADER: &str = include_str!("../shaders/pbr_forward.wgsl");

/// PBR forward rendering pipeline.
///
/// This pipeline implements physically-based rendering with support for
/// multiple light types using a forward rendering approach. Includes shadow
/// mapping support with PCF (Percentage-Closer Filtering) for soft shadows,
/// material texture support for base color, metallic-roughness, and normal maps,
/// IBL (Image-Based Lighting) for environment reflections on metallic surfaces,
/// and atmospheric fog effects.
///
/// # Bind Groups
///
/// - Group 0: Camera uniform buffer
/// - Group 1: Lighting uniform buffer
/// - Group 2: Model uniform buffer
/// - Group 3: Shadow data (texture, sampler, uniform)
/// - Group 4: Material textures (base_color, metallic_roughness, normal, sampler)
/// - Group 5: Skybox cubemap for IBL reflections
/// - Group 6: Fog uniform buffer
///
/// # Example
///
/// ```ignore
/// let pipeline = PbrPipeline::new(
///     &device,
///     surface_format,
///     Some(wgpu::TextureFormat::Depth32Float),
///     true,
/// );
///
/// // During rendering
/// render_pass.set_pipeline(&pipeline.pipeline);
/// render_pass.set_bind_group(0, &camera_bind_group, &[]);
/// render_pass.set_bind_group(1, &lighting_bind_group, &[]);
/// render_pass.set_bind_group(2, &model_bind_group, &[]);
/// render_pass.set_bind_group(3, &shadow_bind_group, &[]);
/// render_pass.set_bind_group(4, &material_texture_bind_group, &[]);
/// render_pass.set_bind_group(5, &skybox_bind_group, &[]);
/// render_pass.set_bind_group(6, &fog_bind_group, &[]);
/// ```
pub struct PbrPipeline {
    /// The compiled render pipeline.
    pub pipeline: RenderPipeline,
    /// Bind group layout for camera uniform (group 0).
    pub camera_bind_group_layout: BindGroupLayout,
    /// Bind group layout for lighting uniform (group 1).
    pub lighting_bind_group_layout: BindGroupLayout,
    /// Bind group layout for model uniform (group 2).
    pub model_bind_group_layout: BindGroupLayout,
    /// Bind group layout for shadow data (group 3).
    pub shadow_bind_group_layout: BindGroupLayout,
    /// Bind group layout for material textures (group 4).
    pub material_texture_bind_group_layout: BindGroupLayout,
    /// Bind group layout for full IBL (group 5): BRDF LUT, irradiance map, prefilter map.
    pub skybox_bind_group_layout: BindGroupLayout,
    /// Bind group layout for fog uniform (group 6).
    pub fog_bind_group_layout: BindGroupLayout,
}

impl PbrPipeline {
    /// Creates a new PBR render pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `surface_format` - The texture format of the render target
    /// * `depth_format` - Optional depth buffer format (e.g., `Depth32Float`)
    ///
    /// # Returns
    ///
    /// A configured PBR pipeline ready for rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let pipeline = PbrPipeline::new(
    ///     &device,
    ///     wgpu::TextureFormat::Bgra8UnormSrgb,
    ///     Some(wgpu::TextureFormat::Depth32Float),
    ///     true,
    /// );
    /// ```
    pub fn new(
        device: &Device,
        surface_format: TextureFormat,
        depth_format: Option<TextureFormat>,
        depth_write_enabled: bool,
    ) -> Self {
        // Create bind group layouts
        let camera_bind_group_layout =
            bindings::create_camera_bind_group_layout(device, "PBR Camera Bind Group Layout");
        let lighting_bind_group_layout =
            bindings::create_lighting_bind_group_layout(device, "PBR Lighting Bind Group Layout");
        let model_bind_group_layout =
            bindings::create_model_bind_group_layout(device, "PBR Model Bind Group Layout");
        let shadow_bind_group_layout =
            bindings::create_shadow_bind_group_layout(device, "PBR Shadow Bind Group Layout");
        let material_texture_bind_group_layout =
            bindings::create_material_texture_bind_group_layout(
                device,
                "PBR Material Texture Bind Group Layout",
            );
        let skybox_bind_group_layout = bindings::create_ibl_bind_group_layout(device);
        let fog_bind_group_layout =
            bindings::create_fog_bind_group_layout(device, "PBR Fog Bind Group Layout");

        // Create pipeline layout with 7 bind groups
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PBR Pipeline Layout"),
            bind_group_layouts: &[
                &camera_bind_group_layout,
                &lighting_bind_group_layout,
                &model_bind_group_layout,
                &shadow_bind_group_layout,
                &material_texture_bind_group_layout,
                &skybox_bind_group_layout,
                &fog_bind_group_layout,
            ],
            immediate_size: 0,
        });

        // Compile the PBR shader
        let shader_module =
            shader::create_shader_module(device, PBR_FORWARD_SHADER, "PBR Forward Shader");

        // Configure depth stencil state if depth format is provided
        let depth_stencil = depth_format.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        // Create the render pipeline
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PBR Render Pipeline"),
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
            skybox_bind_group_layout,
            fog_bind_group_layout,
        }
    }

    /// Creates a camera bind group for the given buffer.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `buffer` - Buffer containing `CameraUniformPbr` data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 0 during rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let camera_uniform = CameraUniformPbr::from_matrices(view, projection, position);
    /// let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
    ///     label: Some("Camera Buffer"),
    ///     contents: bytemuck::cast_slice(&[camera_uniform]),
    ///     usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    /// });
    /// let camera_bind_group = pipeline.create_camera_bind_group(&device, &camera_buffer);
    /// ```
    pub fn create_camera_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        bindings::create_camera_bind_group(
            device,
            &self.camera_bind_group_layout,
            buffer,
            "PBR Camera Bind Group",
        )
    }

    /// Creates a lighting bind group for the given buffer.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `buffer` - Buffer containing `LightingUniform` data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 1 during rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let lighting_uniform = LightingUniform::new();
    /// let lighting_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
    ///     label: Some("Lighting Buffer"),
    ///     contents: bytemuck::cast_slice(&[lighting_uniform]),
    ///     usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    /// });
    /// let lighting_bind_group = pipeline.create_lighting_bind_group(&device, &lighting_buffer);
    /// ```
    pub fn create_lighting_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        bindings::create_lighting_bind_group(
            device,
            &self.lighting_bind_group_layout,
            buffer,
            "PBR Lighting Bind Group",
        )
    }

    /// Creates a model bind group for the given buffer.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `buffer` - Buffer containing `ModelUniformPbr` data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 2 during rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let model_uniform = ModelUniformPbr::from_components(
    ///     transform,
    ///     base_color,
    ///     metallic,
    ///     roughness,
    ///     emissive_color,
    ///     emissive_strength,
    /// );
    /// let model_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
    ///     label: Some("Model Buffer"),
    ///     contents: bytemuck::cast_slice(&[model_uniform]),
    ///     usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    /// });
    /// let model_bind_group = pipeline.create_model_bind_group(&device, &model_buffer);
    /// ```
    pub fn create_model_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        bindings::create_model_bind_group(
            device,
            &self.model_bind_group_layout,
            buffer,
            "PBR Model Bind Group",
        )
    }

    /// Creates a shadow bind group for shadow mapping, contact shadows, and CSM.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `shadow_texture_view` - View of the legacy shadow map depth texture
    /// * `shadow_sampler` - Comparison sampler for PCF shadow sampling
    /// * `shadow_data_buffer` - Buffer containing `ShadowDataUniform` data
    /// * `contact_shadow_buffer` - Buffer containing `ContactShadowUniform` data
    /// * `depth_texture_view` - View of the scene depth texture for contact shadow ray marching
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
            "PBR Shadow Bind Group",
        )
    }

    /// Creates a material texture bind group.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `base_color_view` - Base color / albedo texture view (use white fallback if none)
    /// * `metallic_roughness_view` - Metallic-roughness texture view (G=roughness, B=metallic)
    /// * `normal_view` - Normal map texture view (use flat normal fallback if none)
    /// * `sampler` - Texture sampler for all material textures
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
            "PBR Material Texture Bind Group",
        )
    }

    /// Creates a bind group layout for IBL (Image-Based Lighting) textures.
    ///
    /// This layout is designed for use with the BRDF LUT, pre-filtered environment
    /// map, irradiance map, and related samplers for full IBL support (both
    /// diffuse and specular).
    /// It should be used as Group 5 when enabling full IBL support.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    ///
    /// # Returns
    ///
    /// A bind group layout for IBL textures.
    ///
    /// # Bind Group Layout
    ///
    /// - Binding 0: BRDF LUT texture (`texture_2d<f32>`)
    /// - Binding 1: BRDF LUT sampler (sampler)
    /// - Binding 2: Irradiance map (`texture_cube<f32>`) for diffuse IBL
    /// - Binding 3: IBL sampler (sampler) - shared sampler for IBL cube maps
    /// - Binding 4: Pre-filtered environment map (`texture_cube<f32>`) for specular IBL
    ///
    /// # Note
    ///
    /// This is a standalone layout, not part of the default PbrPipeline.
    /// Users must create a new pipeline with this layout added if they want
    /// to use full IBL rendering.
    pub fn create_ibl_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        bindings::create_ibl_bind_group_layout(device)
    }

    /// Creates an IBL bind group containing the BRDF LUT, irradiance map, and
    /// pre-filtered environment map.
    ///
    /// This bind group can be used with a pipeline that includes the IBL bind
    /// group layout for full image-based lighting support with both diffuse
    /// and specular IBL.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `layout` - The IBL bind group layout (from `create_ibl_bind_group_layout`)
    /// * `brdf_lut` - The BRDF Look-Up Table
    /// * `irradiance_map` - The pre-convolved irradiance map for diffuse IBL
    /// * `prefilter_map` - The pre-filtered environment map for specular IBL
    ///
    /// # Returns
    ///
    /// A bind group for IBL textures.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::{BrdfLut, IrradianceMap, PrefilterMap, PbrPipeline};
    ///
    /// // Generate BRDF LUT
    /// let brdf_lut = BrdfLut::generate(&device, &queue);
    ///
    /// // Generate irradiance map for diffuse IBL
    /// let irradiance_map = IrradianceMap::generate(&device, &queue, &source_cubemap);
    ///
    /// // Generate pre-filtered environment map for specular IBL
    /// let prefilter_map = PrefilterMap::generate(&device, &queue, &source_cubemap);
    ///
    /// // Create IBL bind group layout
    /// let ibl_layout = PbrPipeline::create_ibl_bind_group_layout(&device);
    ///
    /// // Create the bind group
    /// let ibl_bind_group = PbrPipeline::create_ibl_bind_group(
    ///     &device,
    ///     &ibl_layout,
    ///     &brdf_lut,
    ///     &irradiance_map,
    ///     &prefilter_map,
    /// );
    /// ```
    pub fn create_ibl_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        brdf_lut: &crate::brdf_lut::BrdfLut,
        irradiance_map: &crate::irradiance::IrradianceMap,
        prefilter_map: &crate::prefilter::PrefilterMap,
    ) -> wgpu::BindGroup {
        bindings::create_ibl_bind_group(device, layout, brdf_lut, irradiance_map, prefilter_map)
    }

    /// Creates a fog bind group for atmospheric fog effects.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `buffer` - Buffer containing `FogUniform` data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 6 during rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use vibe_renderer::{FogSettings, FogUniform, PbrPipeline};
    /// use wgpu::util::DeviceExt;
    ///
    /// let fog_settings = FogSettings::exponential_squared([0.7, 0.8, 0.9], 0.02);
    /// let fog_uniform = FogUniform::from(&fog_settings);
    /// let fog_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
    ///     label: Some("Fog Buffer"),
    ///     contents: bytemuck::cast_slice(&[fog_uniform]),
    ///     usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    /// });
    /// let fog_bind_group = pipeline.create_fog_bind_group(&device, &fog_buffer);
    /// ```
    pub fn create_fog_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        bindings::create_fog_bind_group(
            device,
            &self.fog_bind_group_layout,
            buffer,
            "PBR Fog Bind Group",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pbr_shader_embedded() {
        // Verify the shader source is properly embedded
        assert!(!PBR_FORWARD_SHADER.is_empty());
        assert!(PBR_FORWARD_SHADER.contains("vs_main"));
        assert!(PBR_FORWARD_SHADER.contains("fs_main"));
        assert!(PBR_FORWARD_SHADER.contains("CameraUniform"));
        assert!(PBR_FORWARD_SHADER.contains("LightingUniform"));
        assert!(PBR_FORWARD_SHADER.contains("ModelUniform"));
        // Verify shadow-related content
        assert!(PBR_FORWARD_SHADER.contains("ShadowData"));
        assert!(PBR_FORWARD_SHADER.contains("shadow_texture"));
        assert!(PBR_FORWARD_SHADER.contains("shadow_sampler"));
        assert!(PBR_FORWARD_SHADER.contains("sample_shadow_pcf"));
        // Verify BRDF LUT / IBL related content
        assert!(PBR_FORWARD_SHADER.contains("BRDF LUT Sampling"));
        assert!(PBR_FORWARD_SHADER.contains("fresnel_schlick_roughness"));
        assert!(PBR_FORWARD_SHADER.contains("sample_brdf_lut"));
        assert!(PBR_FORWARD_SHADER.contains("compute_ibl_specular"));
    }
}
