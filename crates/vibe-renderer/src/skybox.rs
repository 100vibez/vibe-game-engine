//! Skybox rendering for the Vibe renderer.
//!
//! This module provides skybox rendering capabilities including:
//! - Cube map texture management
//! - Full-screen skybox rendering pipeline
//! - Procedural sky fallback
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{Skybox, SkyboxPipeline};
//!
//! // Create a skybox with procedural sky (no texture)
//! let skybox = Skybox::procedural();
//!
//! // Or create with custom intensity
//! let skybox = Skybox::new().with_intensity(1.5);
//!
//! // Create the skybox pipeline
//! let pipeline = SkyboxPipeline::new(
//!     &device,
//!     surface_format,
//!     Some(wgpu::TextureFormat::Depth32Float),
//! );
//! ```

use bevy_ecs::prelude::*;
use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, ColorTargetState, Device, FragmentState, MultisampleState,
    PrimitiveState, Queue, RenderPipeline, Sampler, Texture, TextureFormat, TextureView,
    VertexState,
};

use crate::shader;

/// Embedded skybox shader source.
pub const SKYBOX_SHADER: &str = include_str!("shaders/skybox.wgsl");

/// A cube map texture for skybox rendering.
///
/// Cube maps consist of 6 faces (positive/negative X, Y, Z) that are sampled
/// using a 3D direction vector. They are commonly used for skyboxes and
/// environment reflections.
///
/// # Face Order
///
/// The faces are ordered as follows:
/// - 0: +X (right)
/// - 1: -X (left)
/// - 2: +Y (top)
/// - 3: -Y (bottom)
/// - 4: +Z (front)
/// - 5: -Z (back)
pub struct CubeMapTexture {
    /// The underlying wgpu cube texture.
    pub texture: Texture,
    /// View into the cube texture with Cube dimension.
    pub view: TextureView,
    /// Sampler for the cube texture.
    pub sampler: Sampler,
    /// Width and height of each face in pixels.
    pub size: u32,
}

impl CubeMapTexture {
    /// Creates a new empty cube map texture.
    ///
    /// The texture is created with `RGBA8UnormSrgb` format and can be populated
    /// using `write_face` or `write_all_faces`.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `size` - Width and height of each cube face in pixels
    ///
    /// # Example
    ///
    /// ```ignore
    /// let cube_map = CubeMapTexture::new(&device, 512);
    /// ```
    #[must_use]
    pub fn new(device: &Device, size: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Cube Map Texture"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6, // 6 faces
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Cube Map View"),
            format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
            dimension: Some(wgpu::TextureViewDimension::Cube),
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: Some(6),
            usage: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Cube Map Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        Self {
            texture,
            view,
            sampler,
            size,
        }
    }

    /// Writes image data to a single face of the cube map.
    ///
    /// # Arguments
    ///
    /// * `queue` - The WebGPU queue
    /// * `face` - Face index (0-5: +X, -X, +Y, -Y, +Z, -Z)
    /// * `data` - RGBA8 pixel data (must be size * size * 4 bytes)
    ///
    /// # Panics
    ///
    /// Panics if `face` is greater than 5 or if `data` has incorrect size.
    pub fn write_face(&self, queue: &Queue, face: u32, data: &[u8]) {
        assert!(face < 6, "Face index must be 0-5");
        assert_eq!(
            data.len(),
            (self.size * self.size * 4) as usize,
            "Data size must match face dimensions"
        );

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: face,
                },
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.size * 4),
                rows_per_image: Some(self.size),
            },
            wgpu::Extent3d {
                width: self.size,
                height: self.size,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Writes image data to all 6 faces of the cube map.
    ///
    /// # Arguments
    ///
    /// * `queue` - The WebGPU queue
    /// * `faces` - Array of 6 RGBA8 pixel data slices, one per face
    ///
    /// # Panics
    ///
    /// Panics if any face data has incorrect size.
    pub fn write_all_faces(&self, queue: &Queue, faces: [&[u8]; 6]) {
        for (i, data) in faces.iter().enumerate() {
            self.write_face(queue, i as u32, data);
        }
    }
}

/// Creates a cube map texture with the specified dimensions.
///
/// This is a convenience function that creates an empty cube map ready for
/// pixel data to be written.
///
/// # Arguments
///
/// * `device` - The WebGPU device
/// * `width` - Width of each cube face in pixels
/// * `height` - Height of each cube face in pixels (should equal width for cube maps)
///
/// # Returns
///
/// A new empty `CubeMapTexture`.
#[must_use]
pub fn create_cube_map_texture(device: &Device, width: u32, _height: u32) -> CubeMapTexture {
    CubeMapTexture::new(device, width)
}

/// Creates a cube map texture and populates it with the provided face data.
///
/// # Arguments
///
/// * `device` - The WebGPU device
/// * `queue` - The WebGPU queue
/// * `faces` - Array of 6 RGBA8 pixel data slices (order: +X, -X, +Y, -Y, +Z, -Z)
/// * `width` - Width of each cube face in pixels
/// * `height` - Height of each cube face in pixels
///
/// # Returns
///
/// A `CubeMapTexture` populated with the provided image data.
///
/// # Example
///
/// ```ignore
/// let faces = [
///     &right_face_data[..],
///     &left_face_data[..],
///     &top_face_data[..],
///     &bottom_face_data[..],
///     &front_face_data[..],
///     &back_face_data[..],
/// ];
/// let cube_map = create_cube_map_from_faces(&device, &queue, faces, 512, 512);
/// ```
#[must_use]
pub fn create_cube_map_from_faces(
    device: &Device,
    queue: &Queue,
    faces: [&[u8]; 6],
    width: u32,
    _height: u32,
) -> CubeMapTexture {
    let cube_map = CubeMapTexture::new(device, width);
    cube_map.write_all_faces(queue, faces);
    cube_map
}

/// Skybox component for rendering background sky.
///
/// The skybox can use either a cube map texture for image-based sky
/// or a procedural gradient sky when no texture is provided.
///
/// # Example
///
/// ```ignore
/// use bevy_ecs::prelude::*;
/// use vibe_renderer::Skybox;
///
/// // Procedural sky (no texture)
/// let skybox = Skybox::procedural();
///
/// // With custom intensity
/// let skybox = Skybox::new().with_intensity(1.5);
/// ```
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
pub struct Skybox {
    /// Optional cube map texture for the skybox.
    /// If None, a procedural gradient sky is used.
    pub texture: Option<CubeMapTextureHandle>,
    /// Brightness multiplier for the skybox.
    /// Values greater than 1.0 make the sky brighter (useful for HDR).
    pub intensity: f32,
}

impl Default for Skybox {
    fn default() -> Self {
        Self {
            texture: None,
            intensity: 1.0,
        }
    }
}

impl Skybox {
    /// Creates a new skybox with default settings (procedural sky).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a skybox with procedural gradient sky.
    #[must_use]
    pub fn procedural() -> Self {
        Self {
            texture: None,
            intensity: 1.0,
        }
    }

    /// Sets the intensity (brightness multiplier) for the skybox.
    #[must_use]
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    /// Sets the cube map texture for the skybox.
    #[must_use]
    pub fn with_texture(mut self, handle: CubeMapTextureHandle) -> Self {
        self.texture = Some(handle);
        self
    }
}

/// Handle to a cube map texture resource.
///
/// This is an opaque handle that references a `CubeMapTexture` stored
/// in the render world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CubeMapTextureHandle(pub usize);

/// Skybox uniform data for GPU.
///
/// Contains camera data needed for skybox rendering.
///
/// # Memory Layout
/// - Total size: 144 bytes
/// - Alignment: 16 bytes (mat4x4 alignment)
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SkyboxUniform {
    /// Inverse view-projection matrix for reconstructing world-space ray directions.
    pub inv_view_proj: [[f32; 4]; 4],
    /// Camera position in world space (xyz) with padding (w).
    pub camera_position: [f32; 4],
    /// Skybox parameters: x = intensity, y = `use_texture` (0 or 1), z, w = padding.
    pub params: [f32; 4],
}

impl SkyboxUniform {
    /// Creates a new skybox uniform with default values.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inv_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            camera_position: [0.0, 0.0, 0.0, 1.0],
            params: [1.0, 0.0, 0.0, 0.0], // intensity = 1.0, use_texture = false
        }
    }

    /// Updates the uniform with camera data.
    ///
    /// # Arguments
    ///
    /// * `view` - The camera view matrix
    /// * `projection` - The camera projection matrix
    /// * `camera_pos` - The camera position in world space
    /// * `intensity` - Skybox brightness multiplier
    /// * `use_texture` - Whether to use a cube map texture (true) or procedural sky (false)
    pub fn update(
        &mut self,
        view: glam::Mat4,
        projection: glam::Mat4,
        camera_pos: glam::Vec3,
        intensity: f32,
        use_texture: bool,
    ) {
        // We need the inverse of view_proj to convert from clip space back to world space
        let view_proj = projection * view;
        self.inv_view_proj = view_proj.inverse().to_cols_array_2d();
        self.camera_position = [camera_pos.x, camera_pos.y, camera_pos.z, 1.0];
        self.params = [intensity, if use_texture { 1.0 } else { 0.0 }, 0.0, 0.0];
    }
}

impl Default for SkyboxUniform {
    fn default() -> Self {
        Self::new()
    }
}

/// Skybox render pipeline.
///
/// This pipeline renders a full-screen skybox using a cube map texture
/// or a procedural gradient sky. It uses a vertex shader trick to generate
/// a full-screen triangle without any vertex buffers.
///
/// # Bind Groups
///
/// - Group 0: Skybox uniform buffer (inverse view-projection, camera position, params)
/// - Group 1: Cube map texture and sampler
///
/// # Rendering
///
/// The skybox should be rendered first, before any geometry, with depth
/// testing using `LessEqual` comparison so that geometry properly occludes it.
///
/// # Example
///
/// ```ignore
/// let pipeline = SkyboxPipeline::new(
///     &device,
///     surface_format,
///     Some(wgpu::TextureFormat::Depth32Float),
/// );
///
/// // During rendering
/// render_pass.set_pipeline(&pipeline.pipeline);
/// render_pass.set_bind_group(0, &skybox_uniform_bind_group, &[]);
/// render_pass.set_bind_group(1, &cube_map_bind_group, &[]);
/// render_pass.draw(0..3, 0..1); // Full-screen triangle
/// ```
pub struct SkyboxPipeline {
    /// The compiled render pipeline.
    pub pipeline: RenderPipeline,
    /// Bind group layout for skybox uniform (group 0).
    pub uniform_bind_group_layout: BindGroupLayout,
    /// Bind group layout for cube map texture (group 1).
    pub texture_bind_group_layout: BindGroupLayout,
}

impl SkyboxPipeline {
    /// Creates a new skybox render pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `surface_format` - The texture format of the render target
    /// * `depth_format` - Optional depth buffer format (e.g., `Depth32Float`)
    ///
    /// # Returns
    ///
    /// A configured skybox pipeline ready for rendering.
    #[must_use]
    pub fn new(
        device: &Device,
        surface_format: TextureFormat,
        depth_format: Option<TextureFormat>,
    ) -> Self {
        // Create bind group layout for skybox uniform (group 0)
        let uniform_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Skybox Uniform Bind Group Layout"),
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

        // Create bind group layout for cube map texture (group 1)
        let texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Skybox Texture Bind Group Layout"),
                entries: &[
                    // Cube map texture
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::Cube,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // Sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Skybox Pipeline Layout"),
            bind_group_layouts: &[
                Some(&uniform_bind_group_layout),
                Some(&texture_bind_group_layout),
            ],
            immediate_size: 0,
        });

        // Compile the skybox shader
        let shader_module = shader::create_shader_module(device, SKYBOX_SHADER, "Skybox Shader");

        // Configure depth stencil state
        // Use LessEqual so skybox is rendered at max depth but geometry still occludes it
        let depth_stencil = depth_format.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(false), // Don't write to depth buffer
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        // Create the render pipeline
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Skybox Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[], // No vertex buffers - vertices generated in shader
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None, // Don't cull - we're rendering a full-screen triangle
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
            uniform_bind_group_layout,
            texture_bind_group_layout,
        }
    }

    /// Creates a uniform bind group for the skybox.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `buffer` - Buffer containing `SkyboxUniform` data
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 0 during rendering.
    #[must_use]
    pub fn create_uniform_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Skybox Uniform Bind Group"),
            layout: &self.uniform_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    /// Creates a texture bind group for the skybox cube map.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `cube_map` - The cube map texture to bind
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 1 during rendering.
    #[must_use]
    pub fn create_texture_bind_group(
        &self,
        device: &Device,
        cube_map: &CubeMapTexture,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Skybox Texture Bind Group"),
            layout: &self.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&cube_map.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&cube_map.sampler),
                },
            ],
        })
    }

    /// Creates a texture bind group with explicit view and sampler.
    ///
    /// This is useful when you have a cube map view and sampler from
    /// a different source (e.g., loaded from a file).
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `view` - The cube map texture view
    /// * `sampler` - The texture sampler
    ///
    /// # Returns
    ///
    /// A bind group that can be set at group 1 during rendering.
    #[must_use]
    pub fn create_texture_bind_group_with_view(
        &self,
        device: &Device,
        view: &TextureView,
        sampler: &Sampler,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Skybox Texture Bind Group"),
            layout: &self.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }
}

/// Creates a default 1x1 cube map texture for use when no texture is provided.
///
/// This creates a simple cube map with a single pixel per face, useful as a
/// fallback texture for the skybox pipeline.
///
/// # Arguments
///
/// * `device` - The WebGPU device
/// * `queue` - The WebGPU queue
///
/// # Returns
///
/// A minimal cube map texture that can be bound to the shader.
#[must_use]
pub fn create_default_cube_map(device: &Device, queue: &Queue) -> CubeMapTexture {
    let cube_map = CubeMapTexture::new(device, 1);

    // Create a simple sky blue color for all faces
    let sky_color: [u8; 4] = [135, 206, 235, 255]; // Sky blue

    for face in 0..6 {
        cube_map.write_face(queue, face, &sky_color);
    }

    cube_map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skybox_default() {
        let skybox = Skybox::default();
        assert!(skybox.texture.is_none());
        assert_eq!(skybox.intensity, 1.0);
    }

    #[test]
    fn test_skybox_procedural() {
        let skybox = Skybox::procedural();
        assert!(skybox.texture.is_none());
        assert_eq!(skybox.intensity, 1.0);
    }

    #[test]
    fn test_skybox_with_intensity() {
        let skybox = Skybox::new().with_intensity(2.0);
        assert_eq!(skybox.intensity, 2.0);
    }

    #[test]
    fn test_skybox_uniform_default() {
        let uniform = SkyboxUniform::default();
        assert_eq!(uniform.params[0], 1.0); // intensity
        assert_eq!(uniform.params[1], 0.0); // use_texture = false
    }

    #[test]
    fn test_skybox_uniform_update() {
        let mut uniform = SkyboxUniform::new();
        let view = glam::Mat4::look_at_rh(
            glam::Vec3::new(0.0, 5.0, 10.0),
            glam::Vec3::ZERO,
            glam::Vec3::Y,
        );
        let projection =
            glam::Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let pos = glam::Vec3::new(0.0, 5.0, 10.0);

        uniform.update(view, projection, pos, 1.5, true);

        assert_eq!(uniform.camera_position, [0.0, 5.0, 10.0, 1.0]);
        assert_eq!(uniform.params[0], 1.5); // intensity
        assert_eq!(uniform.params[1], 1.0); // use_texture = true
    }

    #[test]
    fn test_skybox_uniform_size() {
        // 1 mat4x4 (64 bytes) + 2 vec4 (32 bytes) = 96 bytes
        assert_eq!(std::mem::size_of::<SkyboxUniform>(), 96);
    }

    #[test]
    fn test_cube_map_texture_handle() {
        let handle1 = CubeMapTextureHandle(0);
        let handle2 = CubeMapTextureHandle(0);
        let handle3 = CubeMapTextureHandle(1);

        assert_eq!(handle1, handle2);
        assert_ne!(handle1, handle3);
    }
}
