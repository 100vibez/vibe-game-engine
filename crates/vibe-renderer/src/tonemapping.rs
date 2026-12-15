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

use crate::pass::KeptBindGroups;
use crate::work::{CountedDevice, CountedPass, CountedQueue};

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
/// | AgX | Soft, with natural bright colours | Strong coloured lights |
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

    /// AgX by Troy Sobotka, as Blender has it.
    ///
    /// Very bright colours fade to white and keep their hue on the way.
    AgX,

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
            ToneMappingMode::AgX => 5,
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
/// - `bloom_intensity`: The weight of bloom in the picture
/// - `bloom_scale`: From the sum of the levels of bloom to their average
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
    /// The weight of bloom when it is mixed into the picture: 0 leaves the picture as it is.
    pub bloom_intensity: f32,
    /// 1.0 if the shader must encode to sRGB, 0.0 if the target does.
    pub encode_srgb: f32,
    /// The factor that turns the bloom texture, a sum of its levels, into their average.
    pub bloom_scale: f32,
    /// Padding for 16-byte alignment.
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
            bloom_scale: 1.0,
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
/// // Render, with a bind group of `pipeline.bind_group_layout`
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
    /// Creates a new tone mapping pipeline, which draws into `output_format` (typically the
    /// format of the swapchain) with the entry point `fs_main`.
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
                // Factor for the light from the automatic exposure
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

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

        let pipeline = full_screen(
            device,
            &[Some(&bind_group_layout)],
            "fs_main",
            output_format,
        );

        Self {
            pipeline,
            bind_group_layout,
            sampler,
        }
    }

    /// A pipeline of the same shader with the entry point `entry`, which reads the bind group
    /// of this pipeline and, if there is one, a second one with `extra`.
    pub(crate) fn pipeline_with(
        &self,
        device: &Device,
        extra: Option<&BindGroupLayout>,
        entry: &str,
        output_format: TextureFormat,
    ) -> RenderPipeline {
        let layouts = [Some(&self.bind_group_layout), extra];
        let count = if extra.is_some() { 2 } else { 1 };
        full_screen(device, &layouts[..count], entry, output_format)
    }

    /// The bind group of a pass, for this pipeline.
    ///
    /// # Arguments
    ///
    /// * `groups` - The bind groups that the pass keeps
    /// * `hdr_view` - View of the HDR source texture
    /// * `bloom_view` - View of the bloom texture
    /// * `uniform_buffer` - Buffer containing `ToneMappingUniform` data
    /// * `exposure` - Buffer with a factor for the light
    pub(crate) fn bind_group(
        &self,
        groups: &mut KeptBindGroups,
        hdr_view: &TextureView,
        bloom_view: &TextureView,
        uniform_buffer: &Buffer,
        exposure: &Buffer,
    ) -> BindGroup {
        groups.get(&wgpu::BindGroupDescriptor {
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
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: exposure.as_entire_binding(),
                },
            ],
        })
    }

    /// Renders tone mapping from HDR source to LDR output: a render pass into `output_view`
    /// (typically the swapchain) that draws the full-screen triangle with `bind_group`.
    pub fn render(
        &self,
        encoder: &mut CommandEncoder,
        bind_group: &BindGroup,
        output_view: &TextureView,
    ) {
        self.render_with(encoder, &self.pipeline, &[bind_group], output_view);
    }

    /// Draws the full-screen triangle with `pipeline` and its bind groups, in order.
    pub(crate) fn render_with(
        &self,
        encoder: &mut CommandEncoder,
        pipeline: &RenderPipeline,
        bind_groups: &[&BindGroup],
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

        render_pass.set_pipeline(pipeline);
        for (index, group) in (0..).zip(bind_groups) {
            render_pass.set_bind_group(index, *group, &[]);
        }
        render_pass.draw_counted(0..3, 0..1); // Full-screen triangle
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
        device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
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
        queue.upload_buffer(buffer, 0, bytemuck::cast_slice(&[*uniform]));
    }
}

/// The full-screen pipeline of the tone mapping shader with the entry point `entry`.
fn full_screen(
    device: &Device,
    layouts: &[Option<&BindGroupLayout>],
    entry: &str,
    output_format: TextureFormat,
) -> RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Tone Mapping Pipeline Layout"),
        bind_group_layouts: layouts,
        immediate_size: 0,
    });
    let shader_module = shader_module!(device, "tonemapping.wgsl", "Tone Mapping Shader");
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
            entry_point: Some(entry),
            targets: &[Some(wgpu::ColorTargetState {
                format: output_format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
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
        // 8 x f32 = 32 bytes (mode, exposure, gamma, white_point, bloom, sRGB, bloom scale, padding)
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
