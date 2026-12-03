//! Tone mapping for HDR to LDR conversion.
//!
//! This module provides tone mapping operators to convert high dynamic range
//! (HDR) rendered images to low dynamic range (LDR) for display.
//!
//! # Available Tone Mapping Operators
//!
//! - **Reinhard**: Simple global operator, good for general use
//! - **Reinhard Extended**: Allows specifying a white point for better highlight control
//! - **ACES Filmic**: Industry-standard filmic curve used in games and movies
//! - **Uncharted 2**: Filmic curve popularized by Uncharted 2, good for games
//! - **Linear**: Passthrough for debugging (no tone mapping)
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{ToneMappingPipeline, ToneMappingMode, ToneMappingUniform};
//!
//! // Create pipeline
//! let pipeline = ToneMappingPipeline::new(&device, surface_format);
//!
//! // Configure tone mapping
//! let uniform = ToneMappingUniform::new(ToneMappingMode::ACES)
//!     .with_exposure(1.0)
//!     .with_gamma(2.2);
//!
//! // Apply tone mapping in render pass
//! pipeline.render(&mut encoder, &hdr_view, &output_view, &uniform_buffer);
//! ```

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, CommandEncoder, Device, Queue, RenderPipeline, Sampler,
    TextureFormat, TextureView,
};

use crate::shader;

/// Embedded tone mapping shader source.
pub const TONEMAPPING_SHADER: &str = include_str!("shaders/tonemapping.wgsl");

/// Tone mapping mode/operator selection.
///
/// Different tone mapping operators produce different looks. The choice
/// depends on the desired aesthetic and content type.
///
/// # Comparison
///
/// | Operator | Look | Best For |
/// |----------|------|----------|
/// | Reinhard | Soft, muted | General use |
/// | Reinhard Extended | Controlled highlights | Bright scenes |
/// | ACES | Filmic, cinematic | Games, realistic |
/// | Uncharted 2 | Filmic, warm | Games |
/// | Linear | Raw HDR | Debugging |
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum ToneMappingMode {
    /// Simple Reinhard operator.
    ///
    /// Formula: `color / (1 + color)`
    ///
    /// Produces a soft, somewhat muted look. Good for general use but
    /// can lose highlight detail.
    Reinhard,

    /// Extended Reinhard with configurable white point.
    ///
    /// Formula: `color * (1 + color / white^2) / (1 + color)`
    ///
    /// Allows specifying the maximum brightness (white point) to preserve
    /// more highlight detail.
    ReinhardExtended {
        /// The luminance value that maps to white.
        /// Higher values preserve more highlight detail.
        white_point: f32,
    },

    /// ACES (Academy Color Encoding System) filmic tone mapping.
    ///
    /// Industry-standard curve used in film and games. Provides good
    /// contrast and color preservation. This is the recommended default.
    #[default]
    ACES,

    /// Uncharted 2 filmic tone mapping.
    ///
    /// Curve developed for Uncharted 2. Similar to ACES but with a
    /// slightly different characteristic. Good for games.
    Uncharted2,

    /// Linear passthrough (no tone mapping).
    ///
    /// Values are clamped to 0-1 without any curve applied.
    /// Useful for debugging HDR rendering.
    Linear,
}

impl ToneMappingMode {
    /// Returns the shader mode index for this tone mapping mode.
    #[must_use]
    pub fn shader_mode(&self) -> u32 {
        match self {
            ToneMappingMode::Reinhard => 0,
            ToneMappingMode::ReinhardExtended { .. } => 1,
            ToneMappingMode::ACES => 2,
            ToneMappingMode::Uncharted2 => 3,
            ToneMappingMode::Linear => 4,
        }
    }

    /// Returns the white point for extended Reinhard, or default for others.
    #[must_use]
    pub fn white_point(&self) -> f32 {
        match self {
            ToneMappingMode::ReinhardExtended { white_point } => *white_point,
            _ => 4.0, // Default white point
        }
    }
}

/// Tone mapping uniform data for GPU.
///
/// Contains all parameters needed for tone mapping in the shader.
///
/// # Memory Layout
/// - Total size: 32 bytes (2 x vec4)
/// - Alignment: 16 bytes
///
/// # Fields
///
/// - `mode`: Tone mapping operator index (0-4)
/// - `exposure`: Exposure multiplier (pre-tonemapping)
/// - `gamma`: Gamma correction value (typically 2.2)
/// - `white_point`: White point for extended Reinhard
/// - `bloom_intensity`: Bloom effect intensity multiplier
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ToneMappingUniform {
    /// Tone mapping mode index.
    /// 0 = Reinhard, 1 = `ReinhardExtended`, 2 = ACES, 3 = Uncharted2, 4 = Linear
    pub mode: u32,
    /// Exposure multiplier applied before tone mapping.
    /// Values > 1.0 brighten the image, < 1.0 darken it.
    pub exposure: f32,
    /// Gamma correction value for the final output.
    /// Standard displays use 2.2.
    pub gamma: f32,
    /// White point for extended Reinhard tone mapping.
    /// The luminance value that maps to pure white.
    pub white_point: f32,
    /// Bloom intensity multiplier.
    /// Controls how much bloom is added to the final image.
    pub bloom_intensity: f32,
    /// 1.0 if the shader must encode to sRGB, 0.0 if the target does.
    pub encode_srgb: f32,
    /// Padding for 16-byte alignment.
    _padding1: f32,
    _padding2: f32,
}

impl ToneMappingUniform {
    /// Creates a new tone mapping uniform with the specified mode.
    ///
    /// Uses default values:
    /// - exposure: 1.0
    /// - gamma: 2.2
    /// - `white_point`: from mode or 4.0
    ///
    /// # Arguments
    ///
    /// * `mode` - The tone mapping operator to use
    ///
    /// # Example
    ///
    /// ```ignore
    /// let uniform = ToneMappingUniform::new(ToneMappingMode::ACES);
    /// ```
    #[must_use]
    pub fn new(mode: ToneMappingMode) -> Self {
        Self {
            mode: mode.shader_mode(),
            exposure: 1.0,
            gamma: 2.2,
            white_point: mode.white_point(),
            bloom_intensity: 1.0,
            encode_srgb: 0.0,
            _padding1: 0.0,
            _padding2: 0.0,
        }
    }

    /// Creates a uniform with default settings (ACES).
    #[must_use]
    pub fn default_aces() -> Self {
        Self::new(ToneMappingMode::ACES)
    }

    /// Sets the tone mapping mode.
    #[must_use]
    pub fn with_mode(mut self, mode: ToneMappingMode) -> Self {
        self.mode = mode.shader_mode();
        self.white_point = mode.white_point();
        self
    }

    /// Sets the exposure value.
    ///
    /// # Arguments
    ///
    /// * `exposure` - Exposure multiplier (typically 0.1 to 10.0)
    #[must_use]
    pub fn with_exposure(mut self, exposure: f32) -> Self {
        self.exposure = exposure;
        self
    }

    /// Sets the gamma correction value.
    ///
    /// # Arguments
    ///
    /// * `gamma` - Gamma value (typically 2.2 for sRGB displays)
    #[must_use]
    pub fn with_gamma(mut self, gamma: f32) -> Self {
        self.gamma = gamma;
        self
    }

    /// Sets the white point for extended Reinhard.
    ///
    /// # Arguments
    ///
    /// * `white_point` - Luminance value that maps to white
    #[must_use]
    pub fn with_white_point(mut self, white_point: f32) -> Self {
        self.white_point = white_point;
        self
    }

    /// Sets the bloom intensity.
    ///
    /// # Arguments
    ///
    /// * `bloom_intensity` - Bloom effect multiplier (typically 0.0 to 2.0)
    #[must_use]
    pub fn with_bloom_intensity(mut self, bloom_intensity: f32) -> Self {
        self.bloom_intensity = bloom_intensity;
        self
    }

    /// Updates the uniform from a `ToneMappingMode`.
    pub fn set_mode(&mut self, mode: ToneMappingMode) {
        self.mode = mode.shader_mode();
        self.white_point = mode.white_point();
    }

    /// Updates the exposure value.
    pub fn set_exposure(&mut self, exposure: f32) {
        self.exposure = exposure;
    }

    /// Updates the gamma value.
    pub fn set_gamma(&mut self, gamma: f32) {
        self.gamma = gamma;
    }

    /// Updates the bloom intensity.
    pub fn set_bloom_intensity(&mut self, bloom_intensity: f32) {
        self.bloom_intensity = bloom_intensity;
    }
}

impl Default for ToneMappingUniform {
    fn default() -> Self {
        Self::default_aces()
    }
}

/// Tone mapping render pipeline.
///
/// Renders a full-screen quad that samples an HDR texture and applies
/// tone mapping to convert to LDR for display.
///
/// # Bind Groups
///
/// - Group 0:
///   - Binding 0: HDR texture (`texture_2d<f32>`)
///   - Binding 1: HDR sampler (sampler)
///   - Binding 2: Tone mapping uniform buffer
///
/// # Example
///
/// ```ignore
/// let pipeline = ToneMappingPipeline::new(&device, surface_format);
///
/// // Create bind group with HDR texture
/// let bind_group = pipeline.create_bind_group(&device, &hdr_view, &uniform_buffer);
///
/// // Render
/// {
///     let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
///         color_attachments: &[Some(wgpu::RenderPassColorAttachment {
///             view: &swapchain_view,
///             resolve_target: None,
///             ops: wgpu::Operations {
///                 load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
///                 store: wgpu::StoreOp::Store,
///             },
///         })],
///         ..Default::default()
///     });
///     pass.set_pipeline(&pipeline.pipeline);
///     pass.set_bind_group(0, &bind_group, &[]);
///     pass.draw(0..3, 0..1);
/// }
/// ```
pub struct ToneMappingPipeline {
    /// The compiled render pipeline.
    pub pipeline: RenderPipeline,
    /// Bind group layout for HDR input and uniform.
    pub bind_group_layout: BindGroupLayout,
    /// Linear sampler for HDR texture.
    pub sampler: Sampler,
}

impl ToneMappingPipeline {
    /// Creates a new tone mapping pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `output_format` - The texture format of the output (typically swapchain format)
    ///
    /// # Returns
    ///
    /// A configured tone mapping pipeline ready for rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let pipeline = ToneMappingPipeline::new(&device, wgpu::TextureFormat::Bgra8UnormSrgb);
    /// ```
    #[must_use]
    pub fn new(device: &Device, output_format: TextureFormat) -> Self {
        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Tone Mapping Bind Group Layout"),
            entries: &[
                // HDR texture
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
                // Sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // Uniform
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
                // Bloom texture
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Tone Mapping Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Compile shader
        let shader_module =
            shader::create_shader_module(device, TONEMAPPING_SHADER, "Tone Mapping Shader");

        // Create sampler
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Tone Mapping Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        // Create render pipeline
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Tone Mapping Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            bind_group_layout,
            sampler,
        }
    }

    /// Creates a bind group for tone mapping with bloom.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `hdr_view` - View of the HDR source texture
    /// * `bloom_view` - View of the bloom texture
    /// * `uniform_buffer` - Buffer containing `ToneMappingUniform` data
    ///
    /// # Returns
    ///
    /// A bind group for use with this pipeline.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let bind_group = pipeline.create_bind_group(&device, &hdr_view, &bloom_view, &uniform_buffer);
    /// ```
    #[must_use]
    pub fn create_bind_group(
        &self,
        device: &Device,
        hdr_view: &TextureView,
        bloom_view: &TextureView,
        uniform_buffer: &Buffer,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Tone Mapping Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(bloom_view),
                },
            ],
        })
    }

    /// Creates a bind group with a custom sampler.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `hdr_view` - View of the HDR source texture
    /// * `bloom_view` - View of the bloom texture
    /// * `sampler` - Custom sampler for HDR texture
    /// * `uniform_buffer` - Buffer containing `ToneMappingUniform` data
    ///
    /// # Returns
    ///
    /// A bind group for use with this pipeline.
    #[must_use]
    pub fn create_bind_group_with_sampler(
        &self,
        device: &Device,
        hdr_view: &TextureView,
        bloom_view: &TextureView,
        sampler: &Sampler,
        uniform_buffer: &Buffer,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Tone Mapping Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(bloom_view),
                },
            ],
        })
    }

    /// Renders tone mapping from HDR source to LDR output.
    ///
    /// This is a convenience method that creates a render pass and draws
    /// the full-screen tone mapping quad.
    ///
    /// # Arguments
    ///
    /// * `encoder` - The command encoder
    /// * `bind_group` - The bind group with HDR texture and uniform
    /// * `output_view` - The output texture view (typically swapchain)
    ///
    /// # Example
    ///
    /// ```ignore
    /// pipeline.render(&mut encoder, &bind_group, &swapchain_view);
    /// ```
    pub fn render(
        &self,
        encoder: &mut CommandEncoder,
        bind_group: &BindGroup,
        output_view: &TextureView,
    ) {
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Tone Mapping Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, bind_group, &[]);
        render_pass.draw(0..3, 0..1); // Full-screen triangle
    }

    /// Creates a uniform buffer for tone mapping parameters.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `uniform` - The tone mapping parameters
    ///
    /// # Returns
    ///
    /// A buffer containing the uniform data.
    #[must_use]
    pub fn create_uniform_buffer(device: &Device, uniform: &ToneMappingUniform) -> Buffer {
        use wgpu::util::DeviceExt;
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Tone Mapping Uniform Buffer"),
            contents: bytemuck::cast_slice(&[*uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        })
    }

    /// Updates the uniform buffer with new parameters.
    ///
    /// # Arguments
    ///
    /// * `queue` - The WebGPU queue
    /// * `buffer` - The uniform buffer to update
    /// * `uniform` - The new tone mapping parameters
    pub fn update_uniform_buffer(queue: &Queue, buffer: &Buffer, uniform: &ToneMappingUniform) {
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(&[*uniform]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tonemapping_mode_default() {
        let mode = ToneMappingMode::default();
        assert!(matches!(mode, ToneMappingMode::ACES));
    }

    #[test]
    fn test_tonemapping_mode_shader_indices() {
        assert_eq!(ToneMappingMode::Reinhard.shader_mode(), 0);
        assert_eq!(
            ToneMappingMode::ReinhardExtended { white_point: 4.0 }.shader_mode(),
            1
        );
        assert_eq!(ToneMappingMode::ACES.shader_mode(), 2);
        assert_eq!(ToneMappingMode::Uncharted2.shader_mode(), 3);
        assert_eq!(ToneMappingMode::Linear.shader_mode(), 4);
    }

    #[test]
    fn test_tonemapping_mode_white_point() {
        assert_eq!(ToneMappingMode::Reinhard.white_point(), 4.0);
        assert_eq!(ToneMappingMode::ACES.white_point(), 4.0);
        assert_eq!(
            ToneMappingMode::ReinhardExtended { white_point: 8.0 }.white_point(),
            8.0
        );
    }

    #[test]
    fn test_tonemapping_uniform_default() {
        let uniform = ToneMappingUniform::default();
        assert_eq!(uniform.mode, 2); // ACES
        assert_eq!(uniform.exposure, 1.0);
        assert_eq!(uniform.gamma, 2.2);
        assert_eq!(uniform.white_point, 4.0);
        assert_eq!(uniform.bloom_intensity, 1.0);
    }

    #[test]
    fn test_tonemapping_uniform_new() {
        let uniform = ToneMappingUniform::new(ToneMappingMode::Reinhard);
        assert_eq!(uniform.mode, 0);
        assert_eq!(uniform.exposure, 1.0);
        assert_eq!(uniform.gamma, 2.2);
    }

    #[test]
    fn test_tonemapping_uniform_builders() {
        let uniform = ToneMappingUniform::new(ToneMappingMode::ACES)
            .with_exposure(2.0)
            .with_gamma(2.4)
            .with_white_point(6.0);

        assert_eq!(uniform.mode, 2);
        assert_eq!(uniform.exposure, 2.0);
        assert_eq!(uniform.gamma, 2.4);
        assert_eq!(uniform.white_point, 6.0);
    }

    #[test]
    fn test_tonemapping_uniform_setters() {
        let mut uniform = ToneMappingUniform::default();

        uniform.set_mode(ToneMappingMode::Uncharted2);
        assert_eq!(uniform.mode, 3);

        uniform.set_exposure(0.5);
        assert_eq!(uniform.exposure, 0.5);

        uniform.set_gamma(1.8);
        assert_eq!(uniform.gamma, 1.8);
    }

    #[test]
    fn test_tonemapping_uniform_size() {
        // 8 x f32 = 32 bytes (mode, exposure, gamma, white_point, bloom_intensity, padding x3)
        assert_eq!(std::mem::size_of::<ToneMappingUniform>(), 32);
    }

    #[test]
    fn test_tonemapping_shader_embedded() {
        assert!(!TONEMAPPING_SHADER.is_empty());
        assert!(TONEMAPPING_SHADER.contains("vs_main"));
        assert!(TONEMAPPING_SHADER.contains("fs_main"));
        assert!(TONEMAPPING_SHADER.contains("ToneMappingUniform"));
    }
}
