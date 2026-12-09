//! FXAA (Fast Approximate Anti-Aliasing) implementation for Vibe.
//!
//! This module provides a post-process anti-aliasing solution based on
//! Timothy Lottes' FXAA 3.11 algorithm (NVIDIA). FXAA is a fast, single-pass
//! technique that works by detecting edges in the image via luma contrast
//! and blending pixels along those edges to reduce aliasing artifacts.
//!
//! # Algorithm Overview
//!
//! 1. Calculate luma for center pixel and 4 neighbors
//! 2. Compute contrast range (luma max - luma min)
//! 3. If contrast is below threshold, skip (no visible aliasing)
//! 4. Determine if edge is horizontal or vertical
//! 5. Search along edge to find endpoints
//! 6. Calculate blend factor based on edge shape
//! 7. Blend perpendicular to edge direction
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{FxaaPipeline, FxaaSettings, FxaaQuality};
//!
//! // Create FXAA pipeline with default settings
//! let settings = FxaaSettings::default();
//! let fxaa = FxaaPipeline::new(&device, surface_format, settings);
//!
//! // During rendering, after main scene is rendered to a texture
//! fxaa.render(&mut encoder, &source_view, &target_view, width, height, &queue);
//! ```
//!
//! # Quality Presets
//!
//! FXAA supports four quality levels that trade performance for quality:
//!
//! - **Low**: 3 search iterations, fastest but may miss some edges
//! - **Medium**: 5 iterations, good balance (default)
//! - **High**: 8 iterations, higher quality
//! - **Ultra**: 12 iterations, best quality but slowest
//!
//! # References
//!
//! - [FXAA 3.11 Whitepaper by Timothy Lottes (NVIDIA)](http://developer.download.nvidia.com/assets/gamedev/files/sdk/11/FXAA_WhitePaper.pdf)

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, ColorTargetState, Device, FragmentState,
    MultisampleState, PrimitiveState, Queue, RenderPipeline, Sampler, TextureFormat, TextureView,
    VertexState,
};

use crate::{shader, work::prelude::*};

/// Embedded FXAA shader source.
pub const FXAA_SHADER: &str = include_str!("shaders/fxaa.wgsl");

/// FXAA quality presets controlling the number of edge search iterations.
///
/// Higher quality settings use more iterations to find edge endpoints,
/// resulting in better anti-aliasing at the cost of performance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[repr(u32)]
pub enum FxaaQuality {
    /// Fastest quality with 3 search iterations.
    /// May produce some artifacts on complex edges but is very fast.
    Low = 0,
    /// Balanced quality with 5 search iterations.
    /// Good balance of quality and performance.
    #[default]
    Medium = 1,
    /// High quality with 8 search iterations.
    /// Better edge detection at slight performance cost.
    High = 2,
    /// Highest quality with 12 search iterations.
    /// Best anti-aliasing quality but slowest.
    Ultra = 3,
}

impl FxaaQuality {
    /// Returns the number of edge search iterations for this quality level.
    #[must_use]
    pub fn iterations(self) -> u32 {
        match self {
            FxaaQuality::Low => 3,
            FxaaQuality::Medium => 5,
            FxaaQuality::High => 8,
            FxaaQuality::Ultra => 12,
        }
    }

    /// Returns the numeric value of this quality level.
    #[must_use]
    pub fn as_u32(self) -> u32 {
        self as u32
    }

    /// Creates a quality level from a numeric value, clamping to valid range.
    #[must_use]
    pub fn from_u32(value: u32) -> Self {
        match value {
            0 => Self::Low,
            1 => Self::Medium,
            2 => Self::High,
            _ => Self::Ultra,
        }
    }
}

/// FXAA configuration settings.
///
/// These settings control the behavior of the FXAA algorithm, including
/// edge detection thresholds and quality levels.
///
/// # Default Values
///
/// The default settings provide a good balance of quality and performance:
/// - Quality: Medium (5 iterations)
/// - Edge threshold: 0.166 (1/6)
/// - Edge threshold min: 0.0833 (1/12)
/// - Subpixel quality: 0.75
///
/// # Customization
///
/// - Lower `edge_threshold` detects more edges (may slow down and over-blur)
/// - Higher `edge_threshold_min` ignores more dark areas (faster but may miss edges)
/// - Higher `subpixel_quality` blurs more (reduces aliasing but may lose sharpness)
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FxaaSettings {
    /// Quality preset controlling edge search iterations.
    pub quality: FxaaQuality,
    /// Edge detection threshold.
    ///
    /// Lower values detect more edges. The local contrast (luma range) must
    /// exceed `max(edge_threshold_min, luma_max * edge_threshold)` for a pixel
    /// to be considered an edge.
    ///
    /// Range: 0.063 to 0.333. Default: 0.166 (1/6).
    pub edge_threshold: f32,
    /// Minimum edge detection threshold.
    ///
    /// Prevents edge detection in very dark areas where aliasing is less visible.
    ///
    /// Range: 0.0312 to 0.0833. Default: 0.0833 (1/12).
    pub edge_threshold_min: f32,
    /// Sub-pixel anti-aliasing quality.
    ///
    /// Controls the amount of sub-pixel blurring applied to reduce aliasing.
    /// Higher values provide more smoothing but may reduce sharpness.
    ///
    /// Range: 0.0 (off) to 1.0 (full). Default: 0.75.
    pub subpixel_quality: f32,
}

impl Default for FxaaSettings {
    fn default() -> Self {
        Self {
            quality: FxaaQuality::Medium,
            edge_threshold: 0.166,
            edge_threshold_min: 0.0833,
            subpixel_quality: 0.75,
        }
    }
}

impl FxaaSettings {
    /// Creates FXAA settings with the specified quality preset.
    #[must_use]
    pub fn with_quality(quality: FxaaQuality) -> Self {
        Self {
            quality,
            ..Default::default()
        }
    }

    /// Creates FXAA settings optimized for performance.
    /// Uses low quality and relaxed thresholds.
    #[must_use]
    pub fn performance() -> Self {
        Self {
            quality: FxaaQuality::Low,
            edge_threshold: 0.250,
            edge_threshold_min: 0.0833,
            subpixel_quality: 0.50,
        }
    }

    /// Creates FXAA settings optimized for quality.
    /// Uses ultra quality and tighter thresholds.
    #[must_use]
    pub fn quality() -> Self {
        Self {
            quality: FxaaQuality::Ultra,
            edge_threshold: 0.125,
            edge_threshold_min: 0.0625,
            subpixel_quality: 1.0,
        }
    }

    /// Sets the quality preset.
    #[must_use]
    pub fn set_quality(mut self, quality: FxaaQuality) -> Self {
        self.quality = quality;
        self
    }

    /// Sets the edge detection threshold.
    #[must_use]
    pub fn set_edge_threshold(mut self, threshold: f32) -> Self {
        self.edge_threshold = threshold.clamp(0.063, 0.333);
        self
    }

    /// Sets the minimum edge detection threshold.
    #[must_use]
    pub fn set_edge_threshold_min(mut self, threshold: f32) -> Self {
        self.edge_threshold_min = threshold.clamp(0.0312, 0.0833);
        self
    }

    /// Sets the sub-pixel quality.
    #[must_use]
    pub fn set_subpixel_quality(mut self, quality: f32) -> Self {
        self.subpixel_quality = quality.clamp(0.0, 1.0);
        self
    }
}

/// FXAA uniform parameters for GPU.
///
/// This struct is passed to the shader via a uniform buffer.
///
/// # Memory Layout
/// - Total size: 32 bytes
/// - Alignment: 16 bytes (vec4 alignment)
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FxaaParams {
    /// Reciprocal of screen resolution (1.0 / width, 1.0 / height).
    pub texel_size: [f32; 2],
    /// Edge detection threshold.
    pub edge_threshold: f32,
    /// Minimum edge detection threshold.
    pub edge_threshold_min: f32,
    /// Sub-pixel anti-aliasing quality.
    pub subpixel_quality: f32,
    /// Quality preset (0=Low, 1=Medium, 2=High, 3=Ultra).
    pub quality_preset: u32,
    /// Padding for 16-byte alignment.
    pub _padding: [f32; 2],
}

impl FxaaParams {
    /// Creates FXAA params from settings and screen dimensions.
    #[must_use]
    pub fn new(settings: &FxaaSettings, width: u32, height: u32) -> Self {
        Self {
            texel_size: [1.0 / width as f32, 1.0 / height as f32],
            edge_threshold: settings.edge_threshold,
            edge_threshold_min: settings.edge_threshold_min,
            subpixel_quality: settings.subpixel_quality,
            quality_preset: settings.quality.as_u32(),
            _padding: [0.0, 0.0],
        }
    }

    /// Updates the texel size for a new resolution.
    pub fn update_resolution(&mut self, width: u32, height: u32) {
        self.texel_size = [1.0 / width as f32, 1.0 / height as f32];
    }

    /// Updates from settings.
    pub fn update_settings(&mut self, settings: &FxaaSettings) {
        self.edge_threshold = settings.edge_threshold;
        self.edge_threshold_min = settings.edge_threshold_min;
        self.subpixel_quality = settings.subpixel_quality;
        self.quality_preset = settings.quality.as_u32();
    }
}

impl Default for FxaaParams {
    fn default() -> Self {
        Self {
            texel_size: [1.0 / 1920.0, 1.0 / 1080.0],
            edge_threshold: 0.166,
            edge_threshold_min: 0.0833,
            subpixel_quality: 0.75,
            quality_preset: FxaaQuality::Medium.as_u32(),
            _padding: [0.0, 0.0],
        }
    }
}

/// FXAA render pipeline.
///
/// This pipeline applies FXAA anti-aliasing as a post-process effect.
/// It reads from a source texture and writes to a target texture/surface.
///
/// # Bind Group Layout
///
/// - Group 0, Binding 0: Input texture (`texture_2d<f32>`)
/// - Group 0, Binding 1: Input sampler (linear filtering)
/// - Group 0, Binding 2: FXAA params uniform buffer
///
/// # Usage
///
/// ```ignore
/// // Create pipeline once at initialization
/// let fxaa = FxaaPipeline::new(&device, surface_format, FxaaSettings::default());
///
/// // Each frame, after rendering the scene to a texture:
/// fxaa.render(&mut encoder, &scene_texture_view, &swapchain_view, width, height, &queue);
/// ```
pub struct FxaaPipeline {
    /// The compiled render pipeline.
    pub pipeline: RenderPipeline,
    /// Bind group layout for input texture, sampler, and params.
    pub bind_group_layout: BindGroupLayout,
    /// Linear sampler for texture sampling.
    pub sampler: Sampler,
    /// Uniform buffer for FXAA parameters.
    pub params_buffer: Buffer,
    /// Current FXAA settings.
    pub settings: FxaaSettings,
}

impl FxaaPipeline {
    /// Creates a new FXAA render pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `format` - The texture format of the render target
    /// * `settings` - FXAA configuration settings
    ///
    /// # Returns
    ///
    /// A configured FXAA pipeline ready for rendering.
    #[must_use]
    pub fn new(device: &Device, format: TextureFormat, settings: FxaaSettings) -> Self {
        // Create bind group layout for input texture, sampler, and params
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("FXAA Bind Group Layout"),
            entries: &[
                // Input texture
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
                // Params uniform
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
            ],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("FXAA Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Compile the FXAA shader
        let shader_module = shader::create_shader_module(device, FXAA_SHADER, "FXAA Shader");

        // Create the render pipeline
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("FXAA Render Pipeline"),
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
                    format,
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
            depth_stencil: None, // No depth testing for post-process
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        // Create linear sampler for texture sampling
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("FXAA Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 0.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });

        // Create params uniform buffer
        let _params = FxaaParams::new(&settings, 1920, 1080);
        let params_buffer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("FXAA Params Buffer"),
            size: std::mem::size_of::<FxaaParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Initialize the buffer (will be updated with correct resolution on render)
        // Note: We don't write here because we need a queue, will write on first render

        Self {
            pipeline,
            bind_group_layout,
            sampler,
            params_buffer,
            settings,
        }
    }

    /// Updates the FXAA settings.
    ///
    /// The new settings will be applied on the next call to `render`.
    pub fn update_settings(&mut self, settings: FxaaSettings) {
        self.settings = settings;
    }

    /// Creates a bind group for FXAA rendering.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `source_view` - The input texture view to apply FXAA to
    ///
    /// # Returns
    ///
    /// A bind group configured for FXAA rendering.
    #[must_use]
    pub fn create_bind_group(&self, device: &Device, source_view: &TextureView) -> BindGroup {
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("FXAA Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.params_buffer.as_entire_binding(),
                },
            ],
        })
    }

    /// Renders FXAA anti-aliasing from source texture to target.
    ///
    /// This method creates a render pass that reads from the source texture
    /// and writes the anti-aliased result to the target texture.
    ///
    /// # Arguments
    ///
    /// * `encoder` - The command encoder to record commands into
    /// * `source_view` - The input texture view (scene rendered without AA)
    /// * `target_view` - The output texture view (anti-aliased result)
    /// * `width` - Width of the render target in pixels
    /// * `height` - Height of the render target in pixels
    /// * `queue` - The WebGPU queue for buffer updates
    ///
    /// # Example
    ///
    /// ```ignore
    /// let mut encoder = device.create_command_encoder(&Default::default());
    ///
    /// // Render scene to intermediate texture...
    ///
    /// // Apply FXAA
    /// fxaa.render(
    ///     &mut encoder,
    ///     &scene_texture_view,
    ///     &swapchain_view,
    ///     surface_width,
    ///     surface_height,
    ///     &queue,
    /// );
    ///
    /// queue.submit(std::iter::once(encoder.finish()));
    /// ```
    pub fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        source_view: &TextureView,
        target_view: &TextureView,
        width: u32,
        height: u32,
        queue: &Queue,
        device: &Device,
    ) {
        // Update params buffer with current resolution and settings
        let params = FxaaParams::new(&self.settings, width, height);
        queue.upload_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));

        // Create bind group for this render
        let bind_group = self.create_bind_group(device, source_view);

        // Begin render pass
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("FXAA Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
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

        // Set pipeline and bind group
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &bind_group, &[]);

        // Draw full-screen triangle (3 vertices, no vertex buffer)
        render_pass.draw_counted(0..3, 0..1);
    }

    /// Renders FXAA with a pre-created bind group.
    ///
    /// This is useful when you want to reuse a bind group across frames
    /// without recreating it. Note that the params buffer will still be
    /// updated with the current resolution.
    ///
    /// # Arguments
    ///
    /// * `encoder` - The command encoder to record commands into
    /// * `bind_group` - Pre-created bind group from `create_bind_group`
    /// * `target_view` - The output texture view
    /// * `width` - Width of the render target in pixels
    /// * `height` - Height of the render target in pixels
    /// * `queue` - The WebGPU queue for buffer updates
    pub fn render_with_bind_group(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        bind_group: &BindGroup,
        target_view: &TextureView,
        width: u32,
        height: u32,
        queue: &Queue,
    ) {
        // Update params buffer with current resolution and settings
        let params = FxaaParams::new(&self.settings, width, height);
        queue.upload_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));

        // Begin render pass
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("FXAA Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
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

        // Set pipeline and bind group
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, bind_group, &[]);

        // Draw full-screen triangle (3 vertices, no vertex buffer)
        render_pass.draw_counted(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fxaa_quality_iterations() {
        assert_eq!(FxaaQuality::Low.iterations(), 3);
        assert_eq!(FxaaQuality::Medium.iterations(), 5);
        assert_eq!(FxaaQuality::High.iterations(), 8);
        assert_eq!(FxaaQuality::Ultra.iterations(), 12);
    }

    #[test]
    fn test_fxaa_quality_conversion() {
        assert_eq!(FxaaQuality::Low.as_u32(), 0);
        assert_eq!(FxaaQuality::Medium.as_u32(), 1);
        assert_eq!(FxaaQuality::High.as_u32(), 2);
        assert_eq!(FxaaQuality::Ultra.as_u32(), 3);

        assert_eq!(FxaaQuality::from_u32(0), FxaaQuality::Low);
        assert_eq!(FxaaQuality::from_u32(1), FxaaQuality::Medium);
        assert_eq!(FxaaQuality::from_u32(2), FxaaQuality::High);
        assert_eq!(FxaaQuality::from_u32(3), FxaaQuality::Ultra);
        assert_eq!(FxaaQuality::from_u32(255), FxaaQuality::Ultra); // Clamps
    }

    #[test]
    fn test_fxaa_settings_default() {
        let settings = FxaaSettings::default();
        assert_eq!(settings.quality, FxaaQuality::Medium);
        assert!((settings.edge_threshold - 0.166).abs() < 0.001);
        assert!((settings.edge_threshold_min - 0.0833).abs() < 0.001);
        assert!((settings.subpixel_quality - 0.75).abs() < 0.001);
    }

    #[test]
    fn test_fxaa_settings_with_quality() {
        let settings = FxaaSettings::with_quality(FxaaQuality::Ultra);
        assert_eq!(settings.quality, FxaaQuality::Ultra);
    }

    #[test]
    fn test_fxaa_settings_performance() {
        let settings = FxaaSettings::performance();
        assert_eq!(settings.quality, FxaaQuality::Low);
        assert!(settings.edge_threshold > 0.166); // More relaxed
        assert!(settings.subpixel_quality < 0.75); // Less blurring
    }

    #[test]
    fn test_fxaa_settings_quality() {
        let settings = FxaaSettings::quality();
        assert_eq!(settings.quality, FxaaQuality::Ultra);
        assert!(settings.edge_threshold < 0.166); // Tighter
        assert!(settings.subpixel_quality > 0.75); // More blurring
    }

    #[test]
    fn test_fxaa_settings_clamping() {
        let settings = FxaaSettings::default()
            .set_edge_threshold(0.0) // Too low
            .set_edge_threshold_min(1.0) // Too high
            .set_subpixel_quality(2.0); // Too high

        assert!((settings.edge_threshold - 0.063).abs() < 0.001); // Clamped to min
        assert!((settings.edge_threshold_min - 0.0833).abs() < 0.001); // Clamped to max
        assert!((settings.subpixel_quality - 1.0).abs() < 0.001); // Clamped to max
    }

    #[test]
    fn test_fxaa_params_size() {
        // 2 floats (8) + 3 floats (12) + 1 u32 (4) + 2 floats padding (8) = 32 bytes
        assert_eq!(std::mem::size_of::<FxaaParams>(), 32);
    }

    #[test]
    fn test_fxaa_params_new() {
        let settings = FxaaSettings::with_quality(FxaaQuality::High);
        let params = FxaaParams::new(&settings, 1920, 1080);

        assert!((params.texel_size[0] - 1.0 / 1920.0).abs() < 0.00001);
        assert!((params.texel_size[1] - 1.0 / 1080.0).abs() < 0.00001);
        assert_eq!(params.quality_preset, 2); // High
    }

    #[test]
    fn test_fxaa_params_update_resolution() {
        let mut params = FxaaParams::default();
        params.update_resolution(3840, 2160);

        assert!((params.texel_size[0] - 1.0 / 3840.0).abs() < 0.00001);
        assert!((params.texel_size[1] - 1.0 / 2160.0).abs() < 0.00001);
    }

    #[test]
    fn test_fxaa_params_update_settings() {
        let mut params = FxaaParams::default();
        let settings = FxaaSettings::quality();
        params.update_settings(&settings);

        assert_eq!(params.quality_preset, FxaaQuality::Ultra.as_u32());
        assert!((params.edge_threshold - settings.edge_threshold).abs() < 0.001);
    }

    #[test]
    fn test_fxaa_settings_serialization() {
        let settings = FxaaSettings::with_quality(FxaaQuality::High)
            .set_edge_threshold(0.150)
            .set_subpixel_quality(0.80);

        let json = serde_json::to_string(&settings).expect("Failed to serialize");
        let deserialized: FxaaSettings =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(settings, deserialized);
    }
}
