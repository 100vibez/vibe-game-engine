//! PBR (Physically Based Rendering) forward rendering pipeline.
//!
//! This module provides a complete PBR render pipeline with support for:
//! - Multiple light types (directional, point, spot)
//! - Metallic-roughness material workflow
//! - Cook-Torrance BRDF
//!
//! # Bind Group Layout
//!
//! - Group 0: Camera uniform (view, projection, `view_proj`, `camera_position`)
//! - Group 1: Lighting uniform (ambient, directional/point/spot lights)
//! - Group 2: Model uniform (transform, `normal_matrix`, PBR material properties)
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::PbrPipeline;
//!
//! let pbr_pipeline = PbrPipeline::new(
//!     &device,
//!     surface_format,
//!     Some(wgpu::TextureFormat::Depth32Float),
//! );
//!
//! // Create bind groups for rendering
//! let camera_bind_group = pbr_pipeline.create_camera_bind_group(&device, &camera_buffer);
//! let lighting_bind_group = pbr_pipeline.create_lighting_bind_group(&device, &lighting_buffer);
//! let model_bind_group = pbr_pipeline.create_model_bind_group(&device, &model_buffer);
//! ```

use bytemuck::{Pod, Zeroable};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, ColorTargetState, Device, FragmentState, MultisampleState,
    PrimitiveState, RenderPipeline, Sampler, TextureFormat, TextureView, VertexState,
};

use crate::{
    hdr_target::HDR_NORMAL_FORMAT, shader, shadow::DEFAULT_SHADOW_MAP_SIZE, vertex::Vertex,
};

/// Embedded PBR forward shader source.
pub const PBR_FORWARD_SHADER: &str = include_str!("shaders/pbr_forward.wgsl");

/// Camera uniform for PBR rendering.
///
/// Contains all camera matrices and position needed for view-dependent lighting
/// calculations in the PBR shader.
///
/// # Memory Layout
/// - Total size: 208 bytes (13 x vec4)
/// - Alignment: 16 bytes (mat4x4 alignment)
///
/// # Fields
///
/// * `view` - The view matrix (world to camera transform)
/// * `projection` - The projection matrix (camera to clip space)
/// * `view_proj` - Combined view-projection matrix
/// * `camera_position` - World-space camera position (xyz) with padding (w)
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct CameraUniformPbr {
    /// View matrix (world to camera space).
    pub view: [[f32; 4]; 4],
    /// Projection matrix (camera to clip space).
    pub projection: [[f32; 4]; 4],
    /// Combined view-projection matrix.
    pub view_proj: [[f32; 4]; 4],
    /// Camera position in world space (xyz) with padding (w).
    pub camera_position: [f32; 4],
}

impl CameraUniformPbr {
    /// Creates a new camera uniform with identity matrices and origin position.
    #[must_use]
    pub fn new() -> Self {
        Self {
            view: glam::Mat4::IDENTITY.to_cols_array_2d(),
            projection: glam::Mat4::IDENTITY.to_cols_array_2d(),
            view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            camera_position: [0.0, 0.0, 0.0, 1.0],
        }
    }

    /// Creates a camera uniform from matrices and position.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix
    /// * `position` - The camera's world-space position
    #[must_use]
    pub fn from_matrices(view: glam::Mat4, projection: glam::Mat4, position: glam::Vec3) -> Self {
        let view_proj = projection * view;
        Self {
            view: view.to_cols_array_2d(),
            projection: projection.to_cols_array_2d(),
            view_proj: view_proj.to_cols_array_2d(),
            camera_position: [position.x, position.y, position.z, 1.0],
        }
    }

    /// Updates the camera matrices and position.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix
    /// * `position` - The camera's world-space position
    pub fn update(&mut self, view: glam::Mat4, projection: glam::Mat4, position: glam::Vec3) {
        let view_proj = projection * view;
        self.view = view.to_cols_array_2d();
        self.projection = projection.to_cols_array_2d();
        self.view_proj = view_proj.to_cols_array_2d();
        self.camera_position = [position.x, position.y, position.z, 1.0];
    }
}

impl Default for CameraUniformPbr {
    fn default() -> Self {
        Self::new()
    }
}

/// Model uniform for PBR rendering.
///
/// Contains the model transformation matrix, normal matrix, and PBR material
/// properties for a single renderable object.
///
/// # Memory Layout
/// - Total size: 192 bytes (12 x vec4)
/// - Alignment: 16 bytes (mat4x4 alignment)
///
/// The normal matrix is the inverse transpose of the model matrix, used to
/// correctly transform surface normals under non-uniform scaling.
///
/// # Texture Flags
///
/// The `texture_flags` field indicates which textures are present:
/// - Bit 0: has base color texture
/// - Bit 1: has metallic-roughness texture
/// - Bit 2: has normal map texture
/// - Bit 3: has emissive texture
/// - Bit 4: has occlusion texture
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ModelUniformPbr {
    /// Model transformation matrix (local to world space).
    pub model: [[f32; 4]; 4],
    /// Normal matrix (inverse transpose of model matrix for correct normal transforms).
    pub normal_matrix: [[f32; 4]; 4],
    /// Base color (RGBA). Albedo for dielectrics, F0 for metals.
    pub base_color: [f32; 4],
    /// Metallic factor (x), roughness factor (y), emissive strength (z), `normal_scale` (w).
    pub metallic_roughness: [f32; 4],
    /// Emissive color (xyz) with padding (w).
    pub emissive_color: [f32; 4],
    /// Texture flags (x), `ao_strength` (y), padding (z, w).
    /// Flags: bit 0 = `base_color`, bit 1 = `metallic_roughness`, bit 2 = normal,
    ///        bit 3 = emissive, bit 4 = occlusion
    pub texture_params: [f32; 4],
}

impl ModelUniformPbr {
    /// Creates a new model uniform with identity transform and default material.
    #[must_use]
    pub fn new() -> Self {
        Self {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            normal_matrix: glam::Mat4::IDENTITY.to_cols_array_2d(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            // metallic, roughness, emissive_strength, normal_scale
            metallic_roughness: [0.0, 0.5, 1.0, 1.0],
            emissive_color: [0.0, 0.0, 0.0, 0.0],
            // texture_flags, ao_strength, padding, padding
            texture_params: [0.0, 1.0, 0.0, 0.0],
        }
    }

    /// Creates a model uniform from transform and material properties.
    ///
    /// # Arguments
    ///
    /// * `model` - The model transformation matrix
    /// * `base_color` - Base color (RGBA)
    /// * `metallic` - Metallic factor (0.0 = dielectric, 1.0 = metal)
    /// * `roughness` - Roughness factor (0.0 = smooth, 1.0 = rough)
    /// * `emissive_color` - Emissive color (RGB)
    /// * `emissive_strength` - Emissive intensity multiplier
    #[must_use]
    pub fn from_components(
        model: glam::Mat4,
        base_color: glam::Vec4,
        metallic: f32,
        roughness: f32,
        emissive_color: glam::Vec3,
        emissive_strength: f32,
    ) -> Self {
        // Calculate normal matrix (inverse transpose of model matrix)
        let normal_matrix = model.inverse().transpose();

        Self {
            model: model.to_cols_array_2d(),
            normal_matrix: normal_matrix.to_cols_array_2d(),
            base_color: base_color.to_array(),
            metallic_roughness: [metallic, roughness, emissive_strength, 1.0],
            emissive_color: [emissive_color.x, emissive_color.y, emissive_color.z, 0.0],
            texture_params: [0.0, 1.0, 0.0, 0.0],
        }
    }

    /// Updates the model transform, recalculating the normal matrix.
    ///
    /// # Arguments
    ///
    /// * `model` - The new model transformation matrix
    pub fn set_transform(&mut self, model: glam::Mat4) {
        self.model = model.to_cols_array_2d();
        self.normal_matrix = model.inverse().transpose().to_cols_array_2d();
    }

    /// Sets the base color.
    ///
    /// # Arguments
    ///
    /// * `color` - Base color (RGBA)
    pub fn set_base_color(&mut self, color: glam::Vec4) {
        self.base_color = color.to_array();
    }

    /// Sets the metallic and roughness factors.
    ///
    /// # Arguments
    ///
    /// * `metallic` - Metallic factor (0.0 = dielectric, 1.0 = metal)
    /// * `roughness` - Roughness factor (0.0 = smooth, 1.0 = rough)
    pub fn set_metallic_roughness(&mut self, metallic: f32, roughness: f32) {
        self.metallic_roughness[0] = metallic;
        self.metallic_roughness[1] = roughness;
    }

    /// Sets the emissive color and strength.
    ///
    /// # Arguments
    ///
    /// * `color` - Emissive color (RGB)
    /// * `strength` - Emissive intensity multiplier
    pub fn set_emissive(&mut self, color: glam::Vec3, strength: f32) {
        self.emissive_color = [color.x, color.y, color.z, 0.0];
        self.metallic_roughness[2] = strength;
    }

    /// Sets the normal scale factor.
    ///
    /// # Arguments
    ///
    /// * `scale` - Normal map strength (0.0 = flat, 1.0 = full effect)
    pub fn set_normal_scale(&mut self, scale: f32) {
        self.metallic_roughness[3] = scale;
    }

    /// Sets the texture flags indicating which textures are present.
    ///
    /// # Arguments
    ///
    /// * `flags` - Bit flags (see `TextureFlags` in material.rs)
    pub fn set_texture_flags(&mut self, flags: u32) {
        self.texture_params[0] = f32::from_bits(flags);
    }

    /// Sets the ambient occlusion strength.
    ///
    /// # Arguments
    ///
    /// * `strength` - AO strength (0.0 = no AO, 1.0 = full AO)
    pub fn set_ao_strength(&mut self, strength: f32) {
        self.texture_params[1] = strength;
    }
}

impl Default for ModelUniformPbr {
    fn default() -> Self {
        Self::new()
    }
}

/// Shadow data uniform for PBR rendering.
///
/// Contains the light's view-projection matrix and shadow map parameters
/// needed for shadow sampling in the fragment shader.
///
/// # Memory Layout
/// - Total size: 80 bytes (mat4x4 + vec4)
/// - Alignment: 16 bytes (mat4x4 alignment)
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ShadowDataUniform {
    /// Light's view-projection matrix for shadow map lookup.
    pub light_view_proj: [[f32; 4]; 4],
    /// Shadow map size (x), shadow bias (y), padding (z, w).
    pub shadow_params: [f32; 4],
}

impl ShadowDataUniform {
    /// Creates a new shadow data uniform with default values.
    #[must_use]
    pub fn new() -> Self {
        Self {
            light_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            shadow_params: [DEFAULT_SHADOW_MAP_SIZE as f32, 0.005, 0.0, 0.0],
        }
    }

    /// Creates a shadow data uniform from components.
    ///
    /// # Arguments
    ///
    /// * `light_view_proj` - The light's view-projection matrix
    /// * `shadow_map_size` - The size of the shadow map in pixels
    /// * `shadow_bias` - Depth bias to reduce shadow acne (typical: 0.001-0.01)
    #[must_use]
    pub fn from_components(
        light_view_proj: glam::Mat4,
        shadow_map_size: u32,
        shadow_bias: f32,
    ) -> Self {
        Self {
            light_view_proj: light_view_proj.to_cols_array_2d(),
            shadow_params: [shadow_map_size as f32, shadow_bias, 0.0, 0.0],
        }
    }

    /// Updates the light view-projection matrix.
    pub fn set_light_view_proj(&mut self, light_view_proj: glam::Mat4) {
        self.light_view_proj = light_view_proj.to_cols_array_2d();
    }

    /// Updates the shadow map size.
    pub fn set_shadow_map_size(&mut self, size: u32) {
        self.shadow_params[0] = size as f32;
    }

    /// Updates the shadow bias.
    pub fn set_shadow_bias(&mut self, bias: f32) {
        self.shadow_params[1] = bias;
    }
}

impl Default for ShadowDataUniform {
    fn default() -> Self {
        Self::new()
    }
}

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
        // Create bind group layout for camera uniform (group 0)
        // Contains view, projection, view_proj matrices and camera_position
        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Camera Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // Create bind group layout for lighting uniform (group 1)
        // Contains ambient light, directional lights, point lights, spot lights
        let lighting_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Lighting Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // Create bind group layout for model uniform (group 2)
        // Contains model matrix, normal matrix, and PBR material properties
        let model_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Model Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // Create bind group layout for shadow data (group 3)
        // Includes both shadow map and contact shadow bindings
        let shadow_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Shadow Bind Group Layout"),
                entries: &[
                    // binding 0: shadow_texture (texture_depth_2d)
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // binding 1: shadow_sampler (sampler_comparison)
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                        count: None,
                    },
                    // binding 2: shadow_data uniform
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    // binding 3: contact_shadow uniform
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    // binding 4: depth_texture for contact shadow ray marching
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // binding 5: depth_sampler for contact shadow depth sampling
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        // Create bind group layout for material textures (group 4)
        let material_texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Material Texture Bind Group Layout"),
                entries: &[
                    // binding 0: base_color_texture (texture_2d<f32>)
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // binding 1: metallic_roughness_texture (texture_2d<f32>)
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // binding 2: normal_texture (texture_2d<f32>)
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // binding 3: material_sampler (sampler)
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        // Create bind group layout for full IBL (group 5)
        // Uses the existing create_ibl_bind_group_layout which includes:
        // - BRDF LUT (binding 0-1)
        // - Irradiance map for diffuse IBL (binding 2-3)
        // - Prefilter map for specular IBL (binding 4)
        let skybox_bind_group_layout = Self::create_ibl_bind_group_layout(device);

        // Create bind group layout for fog uniform (group 6)
        let fog_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Fog Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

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
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("IBL Bind Group Layout"),
            entries: &[
                // binding 0: brdf_lut (texture_2d<f32>)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 1: brdf_lut_sampler (sampler)
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // binding 2: irradiance_map (texture_cube<f32>) - for diffuse IBL
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::Cube,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 3: ibl_sampler (sampler) - for cube map sampling
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // binding 4: prefilter_map (texture_cube<f32>) - pre-filtered environment map
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::Cube,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        })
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
        brdf_lut: &crate::brdf_lut::BrdfLut,
        irradiance_map: &crate::irradiance::IrradianceMap,
        prefilter_map: &crate::prefilter::PrefilterMap,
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

/// Embedded PBR indirect rendering shader source.
///
/// This shader is used for GPU-driven rendering with storage buffers
/// for object transforms, materials, and visibility indices.
pub const PBR_INDIRECT_SHADER: &str = include_str!("shaders/pbr_indirect.wgsl");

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
/// - Group 7: GPU Scene storage buffers (objects, metadata, materials, `visible_indices`)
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
    #[must_use]
    pub fn new(
        device: &Device,
        surface_format: TextureFormat,
        depth_format: Option<TextureFormat>,
    ) -> Self {
        // Group 0: Camera uniform
        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Indirect Camera Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // Group 1: Lighting uniform
        let lighting_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Indirect Lighting Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // Group 2: Model uniform (unused but needed for layout compatibility)
        let model_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Indirect Model Bind Group Layout (Reserved)"),
                entries: &[],
            });

        // Group 3: Shadow data
        let shadow_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Indirect Shadow Bind Group Layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        // Group 4: Material textures
        let material_texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Indirect Material Texture Bind Group Layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        // Group 5: IBL textures
        let ibl_bind_group_layout = PbrPipeline::create_ibl_bind_group_layout(device);

        // Group 6: Fog uniform
        let fog_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("PBR Indirect Fog Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // Group 7: GPU Scene storage buffers
        let scene_bind_group_layout = Self::create_scene_bind_group_layout(device);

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

        // Create the render pipeline with MRT for normal buffer output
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
            ibl_bind_group_layout,
            fog_bind_group_layout,
            scene_bind_group_layout,
        }
    }

    /// Creates the bind group layout for GPU scene storage buffers (group 7).
    ///
    /// This layout provides access to:
    /// - Object transform data (storage buffer, read-only)
    /// - Object metadata (storage buffer, read-only)
    /// - Material data (storage buffer, read-only)
    /// - Visible indices from GPU culling (storage buffer, read-only)
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    ///
    /// # Returns
    ///
    /// A bind group layout for GPU scene storage buffers.
    #[must_use]
    pub fn create_scene_bind_group_layout(device: &Device) -> BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PBR Indirect Scene Bind Group Layout"),
            entries: &[
                // Binding 0: Object data (transforms)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 1: Object metadata
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 2: Materials
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 3: Visible indices (from GPU culling)
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        })
    }

    /// Creates a scene bind group for GPU-driven rendering.
    ///
    /// This bind group connects the GPU scene storage buffers to the shader.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `object_data_buffer` - Buffer containing `ObjectData` (transforms)
    /// * `object_metadata_buffer` - Buffer containing `ObjectMetadata`
    /// * `material_buffer` - Buffer containing `MaterialData`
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
    #[must_use]
    pub fn create_scene_bind_group(
        &self,
        device: &Device,
        object_data_buffer: &Buffer,
        object_metadata_buffer: &Buffer,
        material_buffer: &Buffer,
        visible_indices_buffer: &Buffer,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Indirect Scene Bind Group"),
            layout: &self.scene_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: object_data_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: object_metadata_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: material_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: visible_indices_buffer.as_entire_binding(),
                },
            ],
        })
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
    #[must_use]
    pub fn create_camera_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Indirect Camera Bind Group"),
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
    /// * `buffer` - Buffer containing lighting uniform data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 1 during rendering.
    #[must_use]
    pub fn create_lighting_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Indirect Lighting Bind Group"),
            layout: &self.lighting_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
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
    #[must_use]
    pub fn create_empty_model_bind_group(&self, device: &Device) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Indirect Empty Model Bind Group"),
            layout: &self.model_bind_group_layout,
            entries: &[],
        })
    }

    /// Creates a shadow bind group.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `shadow_texture_view` - View of the shadow map depth texture
    /// * `shadow_sampler` - Comparison sampler for PCF shadow sampling
    /// * `shadow_data_buffer` - Buffer containing shadow data uniform
    /// * `contact_shadow_buffer` - Buffer containing contact shadow uniform
    /// * `depth_texture_view` - View of the scene depth texture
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
            label: Some("PBR Indirect Shadow Bind Group"),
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
    /// * `base_color_view` - Base color texture view
    /// * `metallic_roughness_view` - Metallic-roughness texture view
    /// * `normal_view` - Normal map texture view
    /// * `sampler` - Texture sampler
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
            label: Some("PBR Indirect Material Texture Bind Group"),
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
    #[must_use]
    pub fn create_fog_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR Indirect Fog Bind Group"),
            layout: &self.fog_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    /// Returns a reference to the IBL bind group layout.
    ///
    /// This can be used to create IBL bind groups compatible with this pipeline.
    #[inline]
    #[must_use]
    pub fn ibl_bind_group_layout(&self) -> &BindGroupLayout {
        &self.ibl_bind_group_layout
    }

    /// Returns a reference to the scene bind group layout.
    ///
    /// This can be used to create scene bind groups compatible with this pipeline.
    #[inline]
    #[must_use]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_camera_uniform_pbr_default() {
        let uniform = CameraUniformPbr::default();
        assert_eq!(uniform.view, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.projection, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.view_proj, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.camera_position, [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn test_camera_uniform_pbr_from_matrices() {
        let view = glam::Mat4::look_at_rh(
            glam::Vec3::new(0.0, 5.0, 10.0),
            glam::Vec3::ZERO,
            glam::Vec3::Y,
        );
        let projection =
            glam::Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let position = glam::Vec3::new(0.0, 5.0, 10.0);

        let uniform = CameraUniformPbr::from_matrices(view, projection, position);
        assert_eq!(uniform.view, view.to_cols_array_2d());
        assert_eq!(uniform.projection, projection.to_cols_array_2d());
        assert_eq!(uniform.view_proj, (projection * view).to_cols_array_2d());
        assert_eq!(uniform.camera_position, [0.0, 5.0, 10.0, 1.0]);
    }

    #[test]
    fn test_camera_uniform_pbr_update() {
        let mut uniform = CameraUniformPbr::new();
        let view = glam::Mat4::look_at_rh(
            glam::Vec3::new(1.0, 2.0, 3.0),
            glam::Vec3::ZERO,
            glam::Vec3::Y,
        );
        let projection = glam::Mat4::perspective_rh(1.0, 1.0, 0.1, 100.0);
        let position = glam::Vec3::new(1.0, 2.0, 3.0);

        uniform.update(view, projection, position);
        assert_eq!(uniform.camera_position, [1.0, 2.0, 3.0, 1.0]);
    }

    #[test]
    fn test_model_uniform_pbr_default() {
        let uniform = ModelUniformPbr::default();
        assert_eq!(uniform.model, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(
            uniform.normal_matrix,
            glam::Mat4::IDENTITY.to_cols_array_2d()
        );
        assert_eq!(uniform.base_color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(uniform.metallic_roughness[0], 0.0); // metallic
        assert_eq!(uniform.metallic_roughness[1], 0.5); // roughness
        assert_eq!(uniform.metallic_roughness[2], 1.0); // emissive_strength
    }

    #[test]
    fn test_model_uniform_pbr_from_components() {
        let model = glam::Mat4::from_scale(glam::Vec3::new(2.0, 2.0, 2.0));
        let base_color = glam::Vec4::new(1.0, 0.0, 0.0, 1.0);
        let metallic = 0.8;
        let roughness = 0.3;
        let emissive_color = glam::Vec3::new(0.0, 1.0, 0.0);
        let emissive_strength = 2.0;

        let uniform = ModelUniformPbr::from_components(
            model,
            base_color,
            metallic,
            roughness,
            emissive_color,
            emissive_strength,
        );

        assert_eq!(uniform.model, model.to_cols_array_2d());
        assert_eq!(uniform.base_color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(uniform.metallic_roughness[0], 0.8);
        assert_eq!(uniform.metallic_roughness[1], 0.3);
        assert_eq!(uniform.metallic_roughness[2], 2.0);
        assert_eq!(uniform.emissive_color, [0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn test_model_uniform_pbr_set_transform() {
        let mut uniform = ModelUniformPbr::new();
        let model = glam::Mat4::from_translation(glam::Vec3::new(1.0, 2.0, 3.0));

        uniform.set_transform(model);
        assert_eq!(uniform.model, model.to_cols_array_2d());

        // Normal matrix should be inverse transpose
        let expected_normal = model.inverse().transpose();
        assert_eq!(uniform.normal_matrix, expected_normal.to_cols_array_2d());
    }

    #[test]
    fn test_model_uniform_pbr_set_base_color() {
        let mut uniform = ModelUniformPbr::new();
        uniform.set_base_color(glam::Vec4::new(0.5, 0.5, 0.5, 1.0));
        assert_eq!(uniform.base_color, [0.5, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn test_model_uniform_pbr_set_metallic_roughness() {
        let mut uniform = ModelUniformPbr::new();
        uniform.set_metallic_roughness(1.0, 0.2);
        assert_eq!(uniform.metallic_roughness[0], 1.0);
        assert_eq!(uniform.metallic_roughness[1], 0.2);
    }

    #[test]
    fn test_model_uniform_pbr_set_emissive() {
        let mut uniform = ModelUniformPbr::new();
        uniform.set_emissive(glam::Vec3::new(1.0, 0.5, 0.0), 3.0);
        assert_eq!(uniform.emissive_color, [1.0, 0.5, 0.0, 0.0]);
        assert_eq!(uniform.metallic_roughness[2], 3.0);
    }

    #[test]
    fn test_camera_uniform_pbr_size() {
        // 3 mat4x4 (3 * 64 = 192) + 1 vec4 (16) = 208 bytes
        assert_eq!(std::mem::size_of::<CameraUniformPbr>(), 208);
    }

    #[test]
    fn test_model_uniform_pbr_size() {
        // 2 mat4x4 (2 * 64 = 128) + 4 vec4 (4 * 16 = 64) = 192 bytes
        assert_eq!(std::mem::size_of::<ModelUniformPbr>(), 192);
    }

    #[test]
    fn test_model_uniform_pbr_texture_flags() {
        let mut uniform = ModelUniformPbr::new();

        // Default should have no texture flags
        assert_eq!(uniform.texture_params[0], 0.0);

        // Set texture flags
        uniform.set_texture_flags(0b111); // base_color, metallic_roughness, normal
        assert_eq!(f32::to_bits(uniform.texture_params[0]), 0b111);
    }

    #[test]
    fn test_model_uniform_pbr_ao_strength() {
        let mut uniform = ModelUniformPbr::new();

        // Default should be 1.0
        assert_eq!(uniform.texture_params[1], 1.0);

        // Set AO strength
        uniform.set_ao_strength(0.5);
        assert_eq!(uniform.texture_params[1], 0.5);
    }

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

    #[test]
    fn test_shadow_data_uniform_default() {
        let uniform = ShadowDataUniform::default();
        assert_eq!(
            uniform.light_view_proj,
            glam::Mat4::IDENTITY.to_cols_array_2d()
        );
        assert_eq!(uniform.shadow_params[0], DEFAULT_SHADOW_MAP_SIZE as f32);
        assert_eq!(uniform.shadow_params[1], 0.005); // default bias
    }

    #[test]
    fn test_shadow_data_uniform_from_components() {
        let view_proj = glam::Mat4::perspective_rh(1.0, 1.0, 0.1, 100.0);
        let uniform = ShadowDataUniform::from_components(view_proj, 2048, 0.01);

        assert_eq!(uniform.light_view_proj, view_proj.to_cols_array_2d());
        assert_eq!(uniform.shadow_params[0], 2048.0);
        assert_eq!(uniform.shadow_params[1], 0.01);
    }

    #[test]
    fn test_shadow_data_uniform_setters() {
        let mut uniform = ShadowDataUniform::new();

        let new_view_proj = glam::Mat4::orthographic_rh(-10.0, 10.0, -10.0, 10.0, 0.1, 100.0);
        uniform.set_light_view_proj(new_view_proj);
        assert_eq!(uniform.light_view_proj, new_view_proj.to_cols_array_2d());

        uniform.set_shadow_map_size(4096);
        assert_eq!(uniform.shadow_params[0], 4096.0);

        uniform.set_shadow_bias(0.002);
        assert_eq!(uniform.shadow_params[1], 0.002);
    }

    #[test]
    fn test_shadow_data_uniform_size() {
        // 1 mat4x4 (64 bytes) + 1 vec4 (16 bytes) = 80 bytes
        assert_eq!(std::mem::size_of::<ShadowDataUniform>(), 80);
    }
}
