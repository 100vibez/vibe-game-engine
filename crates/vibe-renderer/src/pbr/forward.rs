//! PBR forward rendering pipeline.
//!
//! This module provides the [`PbrPipeline`] struct for physically-based rendering
//! using a forward rendering approach with support for multiple light types,
//! shadow mapping, IBL, and fog effects.

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, ColorTargetState, Device, FragmentState, MultisampleState,
    PrimitiveState, RenderPipeline, Sampler, TextureFormat, TextureView, VertexState,
};

use crate::{
    brdf_lut::BrdfLut, hdr_target::HDR_NORMAL_FORMAT, irradiance::IrradianceMap,
    prefilter::PrefilterMap, shader, vertex::Vertex,
};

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
/// - Group 4: Material textures (`base_color`, `metallic_roughness`, normal, sampler)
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
    /// );
    /// ```
    #[must_use]
    pub fn new(
        device: &Device,
        surface_format: TextureFormat,
        depth_format: Option<TextureFormat>,
    ) -> Self {
        // Create bind group layouts using the bindings module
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
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        // Create the render pipeline with MRT for normal buffer output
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
                targets: &[
                    // Location 0: HDR color + reflection mask
                    Some(ColorTargetState {
                        format: surface_format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    // Location 1: World-space normals + roughness (for SSR/SSAO)
                    Some(ColorTargetState {
                        format: HDR_NORMAL_FORMAT,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                ],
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
    #[must_use]
    pub fn create_camera_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Camera Bind Group"),
            layout: &self.camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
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
    #[must_use]
    pub fn create_lighting_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Lighting Bind Group"),
            layout: &self.lighting_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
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
    #[must_use]
    pub fn create_model_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Model Bind Group"),
            layout: &self.model_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    /// Creates a shadow bind group for shadow mapping and contact shadows.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `shadow_texture_view` - View of the shadow map depth texture
    /// * `shadow_sampler` - Comparison sampler for PCF shadow sampling
    /// * `shadow_data_buffer` - Buffer containing `ShadowDataUniform` data
    /// * `contact_shadow_buffer` - Buffer containing `ContactShadowUniform` data
    /// * `depth_texture_view` - View of the scene depth texture for contact shadow ray marching
    /// * `depth_sampler` - Filtering sampler for depth texture sampling
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 3 during rendering.
    #[must_use]
    pub fn create_shadow_bind_group(
        &self,
        device: &Device,
        shadow_texture_view: &TextureView,
        shadow_sampler: &Sampler,
        shadow_data_buffer: &Buffer,
        contact_shadow_buffer: &Buffer,
        depth_texture_view: &TextureView,
        depth_sampler: &Sampler,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Shadow Bind Group"),
            layout: &self.shadow_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(shadow_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: shadow_data_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: contact_shadow_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(depth_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(depth_sampler),
                },
            ],
        })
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
    #[must_use]
    pub fn create_material_texture_bind_group(
        &self,
        device: &Device,
        base_color_view: &TextureView,
        metallic_roughness_view: &TextureView,
        normal_view: &TextureView,
        sampler: &Sampler,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Material Texture Bind Group"),
            layout: &self.material_texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(base_color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(metallic_roughness_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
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
    /// - Binding 0: BRDF LUT texture (`texture_2d`<f32>)
    /// - Binding 1: BRDF LUT sampler (sampler)
    /// - Binding 2: Irradiance map (`texture_cube`<f32>) for diffuse IBL
    /// - Binding 3: IBL sampler (sampler) - shared sampler for IBL cube maps
    /// - Binding 4: Pre-filtered environment map (`texture_cube`<f32>) for specular IBL
    ///
    /// # Note
    ///
    /// This is a standalone layout, not part of the default `PbrPipeline`.
    /// Users must create a new pipeline with this layout added if they want
    /// to use full IBL rendering.
    #[must_use]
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
    #[must_use]
    pub fn create_ibl_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        brdf_lut: &BrdfLut,
        irradiance_map: &IrradianceMap,
        prefilter_map: &PrefilterMap,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("IBL Bind Group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&brdf_lut.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&brdf_lut.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&irradiance_map.view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&irradiance_map.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&prefilter_map.view),
                },
            ],
        })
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
    #[must_use]
    pub fn create_fog_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Fog Bind Group"),
            layout: &self.fog_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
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
