//! Bloom post-processing effect for HDR rendering.
//!
//! This module provides a physically-based bloom effect that creates a glowing
//! halo around bright areas in the scene. The implementation uses a multi-pass
//! progressive downsample/upsample approach based on the Call of Duty: Advanced
//! Warfare presentation.
//!
//! # Algorithm
//!
//! 1. **Downsample Pass**: Extract pixels above the brightness threshold and
//!    progressively downsample using a 13-tap filter with Karis average to
//!    prevent fireflies from very bright pixels.
//!
//! 2. **Upsample Pass**: Starting from the smallest mip level, upsample with
//!    a 9-tap tent filter and additively blend with the next larger mip level.
//!
//! 3. **Composite**: The resulting bloom texture is added to the HDR scene
//!    before tonemapping.
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{BloomPipeline, BloomSettings};
//!
//! // Create bloom pipeline with default settings
//! let settings = BloomSettings::default();
//! let bloom = BloomPipeline::new(&device, width, height, &settings);
//!
//! // During rendering
//! let bloom_texture = bloom.render(&device, &mut encoder, &hdr_texture_view);
//!
//! // Add bloom_texture to final composite with tonemapping
//! ```
//!
//! # References
//!
//! - [Call of Duty: Advanced Warfare - Next Generation Post-Processing](https://www.iryoku.com/next-generation-post-processing-in-call-of-duty-advanced-warfare/)
//! - [LearnOpenGL: Bloom](https://learnopengl.com/Advanced-Lighting/Bloom)

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, Device, RenderPipeline, Sampler, Texture, TextureView,
};

use crate::shader;
use crate::work::{CountedDevice, CountedPass};

/// Embedded bloom shader source.
pub const BLOOM_SHADER: &str = include_str!("shaders/bloom.wgsl");

/// Default number of mip levels for bloom blur iterations.
pub const DEFAULT_BLOOM_MIP_LEVELS: u32 = 5;

/// Settings for the bloom post-processing effect.
///
/// These settings control the appearance and performance of the bloom effect.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::BloomSettings;
///
/// // Create custom bloom settings
/// let settings = BloomSettings {
///     threshold: 0.8,      // Lower threshold = more bloom
///     intensity: 1.5,      // Higher intensity = stronger glow
///     knee: 0.2,           // Softer threshold transition
///     mip_levels: 6,       // More blur iterations
/// };
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloomSettings {
    /// Brightness threshold for bloom extraction.
    ///
    /// Pixels with brightness below this value won't contribute to bloom.
    /// Lower values create more bloom, higher values are more selective.
    ///
    /// Default: 1.0
    pub threshold: f32,

    /// How much of the glow is added to the picture, when it is tone mapped.
    ///
    /// Default: 0.04, so that the glow does not cover the scene.
    pub intensity: f32,

    /// Soft threshold knee.
    ///
    /// Controls the smoothness of the threshold transition. Higher values
    /// create a softer, more gradual transition near the threshold.
    ///
    /// Default: 0.1
    pub knee: f32,

    /// Number of mip levels for blur iterations.
    ///
    /// More mip levels create larger blur radii but cost more performance.
    /// Each level halves the resolution.
    ///
    /// Default: 5 (creates blur at 1/32 resolution)
    pub mip_levels: u32,
}

impl Default for BloomSettings {
    fn default() -> Self {
        Self {
            // Only light above white glows, with no soft start below it, and the glow is
            // weak, so that it does not cover the scene.
            threshold: 1.0,
            intensity: 0.04,
            knee: 0.0,
            mip_levels: DEFAULT_BLOOM_MIP_LEVELS,
        }
    }
}

/// Uniform buffer data for bloom shader parameters.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct BloomParams {
    /// Brightness threshold (x), knee (y), `texel_size_x` (z), `texel_size_y` (w).
    threshold_knee_texel: [f32; 4],
    /// Intensity (x), `mip_level` (y), `is_first_downsample` (z), padding (w).
    intensity_mip_first: [f32; 4],
}

impl BloomParams {
    fn new(
        threshold: f32,
        knee: f32,
        texel_size: [f32; 2],
        intensity: f32,
        mip_level: u32,
        is_first: bool,
    ) -> Self {
        Self {
            threshold_knee_texel: [threshold, knee, texel_size[0], texel_size[1]],
            intensity_mip_first: [
                intensity,
                mip_level as f32,
                if is_first { 1.0 } else { 0.0 },
                0.0,
            ],
        }
    }
}

fn create_params_buffer(device: &Device, params: &BloomParams) -> Buffer {
    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Bloom Params Buffer"),
        contents: bytemuck::bytes_of(params),
        usage: wgpu::BufferUsages::UNIFORM,
    })
}

/// Bloom post-processing pipeline.
///
/// Implements a physically-based bloom effect using progressive downsampling
/// and upsampling with high-quality filters.
///
/// # Performance
///
/// The bloom effect is relatively lightweight due to working at progressively
/// lower resolutions. With 5 mip levels, most of the work is done at 1/16
/// to 1/32 of the original resolution.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::{BloomPipeline, BloomSettings};
///
/// // Create bloom pipeline
/// let settings = BloomSettings::default();
/// let mut bloom = BloomPipeline::new(&device, 1920, 1080, &settings);
///
/// // On window resize
/// bloom.resize(&device, new_width, new_height);
///
/// // During frame rendering
/// let bloom_result = bloom.render(&device, &mut encoder, &hdr_texture_view);
/// ```
pub struct BloomPipeline {
    /// Downsample render pipeline.
    downsample_pipeline: RenderPipeline,
    /// Upsample render pipeline.
    upsample_pipeline: RenderPipeline,
    /// Bind group layout for bloom passes.
    bind_group_layout: BindGroupLayout,
    /// Linear sampler for texture sampling.
    sampler: Sampler,
    /// Intermediate textures at each mip level.
    mip_textures: Vec<Texture>,
    /// Texture views for each mip level (wrapped in Arc for sharing with PassResources).
    mip_views: Vec<Arc<TextureView>>,
    /// Bind groups for downsample passes.
    downsample_bind_groups: Vec<BindGroup>,
    /// Bind groups for upsample passes.
    upsample_bind_groups: Vec<BindGroup>,
    /// Parameters of each downsample pass. Made again after a change of the settings or size.
    downsample_params: Vec<Buffer>,
    /// Parameters of each upsample pass, by the level it draws.
    upsample_params: Vec<Buffer>,
    /// Current bloom settings.
    settings: BloomSettings,
    /// Current width.
    width: u32,
    /// Current height.
    height: u32,
}

impl BloomPipeline {
    /// Creates a new bloom pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `width` - Initial render target width
    /// * `height` - Initial render target height
    /// * `settings` - Bloom effect settings
    ///
    /// # Returns
    ///
    /// A configured bloom pipeline ready for rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let settings = BloomSettings::default();
    /// let bloom = BloomPipeline::new(&device, 1920, 1080, &settings);
    /// ```
    #[must_use]
    pub fn new(device: &Device, width: u32, height: u32, settings: &BloomSettings) -> Self {
        // Create bind group layout for bloom passes
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Bloom Bind Group Layout"),
            entries: &[
                // Source texture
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
                // Bloom parameters uniform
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
                // Factor for the light from the automatic exposure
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
            ],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Bloom Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Compile the bloom shader
        let shader_module = shader::create_shader_module(device, BLOOM_SHADER, "Bloom Shader");

        // Create downsample pipeline
        let downsample_pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Bloom Downsample Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: Some("vs_fullscreen"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: Some("fs_downsample"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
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
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // Create upsample pipeline
        let upsample_pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Bloom Upsample Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: Some("vs_fullscreen"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: Some("fs_upsample"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    // Additive blending for upsample
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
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
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // Create sampler
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Bloom Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let mut pipeline = Self {
            downsample_pipeline,
            upsample_pipeline,
            bind_group_layout,
            sampler,
            mip_textures: Vec::new(),
            mip_views: Vec::new(),
            downsample_bind_groups: Vec::new(),
            upsample_bind_groups: Vec::new(),
            downsample_params: Vec::new(),
            upsample_params: Vec::new(),
            settings: *settings,
            width,
            height,
        };

        // Create intermediate textures and bind groups
        pipeline.create_textures(device);

        pipeline
    }

    /// Creates intermediate textures for bloom mip chain.
    fn create_textures(&mut self, device: &Device) {
        self.mip_textures.clear();
        self.mip_views.clear();
        self.downsample_bind_groups.clear();
        self.upsample_bind_groups.clear();
        self.downsample_params.clear();
        self.upsample_params.clear();

        let mip_count = self.settings.mip_levels as usize;

        // Create textures for each mip level
        let mut mip_width = self.width / 2;
        let mut mip_height = self.height / 2;

        for i in 0..mip_count {
            // Ensure minimum size
            mip_width = mip_width.max(1);
            mip_height = mip_height.max(1);

            let texture = device.make_texture(&wgpu::TextureDescriptor {
                label: Some(&format!("Bloom Mip {i}")),
                size: wgpu::Extent3d {
                    width: mip_width,
                    height: mip_height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });

            let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()));

            self.mip_textures.push(texture);
            self.mip_views.push(view);

            mip_width /= 2;
            mip_height /= 2;
        }

        // Note: Bind groups will be created during render() since they need the source texture
    }

    /// Resizes the bloom pipeline for a new render target size.
    ///
    /// Call this when the window or render target is resized.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `width` - New render target width
    /// * `height` - New render target height
    ///
    /// # Example
    ///
    /// ```ignore
    /// // On window resize
    /// bloom.resize(&device, new_width, new_height);
    /// ```
    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.create_textures(device);
        }
    }

    /// Updates the bloom settings.
    ///
    /// # Arguments
    ///
    /// * `settings` - New bloom settings
    pub fn update_settings(&mut self, settings: &BloomSettings) {
        self.settings = *settings;
        self.downsample_params.clear();
        self.upsample_params.clear();
    }

    /// Creates the parameters of each pass, which depend only on the settings and the size.
    /// Each pass has a buffer of its own, as they all run in one submission.
    fn create_params(&mut self, device: &Device) {
        let settings = self.settings;
        let half = (self.width / 2, self.height / 2);
        let create = |level: usize, is_first: bool| {
            let size = [half.0 >> level, half.1 >> level].map(|side| side.max(1));
            let params = BloomParams::new(
                settings.threshold,
                settings.knee,
                size.map(|side| 1.0 / side as f32),
                settings.intensity,
                level as u32,
                is_first, // Only the first pass applies the threshold
            );
            create_params_buffer(device, &params)
        };
        let levels = settings.mip_levels as usize;
        self.downsample_params = (0..levels).map(|level| create(level, level == 0)).collect();
        let upsample = 0..levels.saturating_sub(1);
        self.upsample_params = upsample.map(|level| create(level, false)).collect();
    }

    /// Renders the bloom effect.
    ///
    /// Takes an HDR source texture and produces a bloom texture that should
    /// be added to the final composite.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `encoder` - Command encoder for recording render passes
    /// * `source_hdr` - The source HDR texture view
    ///
    /// # Returns
    ///
    /// A reference to the bloom result texture view at the first mip level.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let bloom_result = bloom.render(&device, &mut encoder, &hdr_texture_view);
    /// // Use bloom_result in final composite pass
    /// ```
    pub fn render<'a>(
        &'a mut self,
        device: &Device,
        encoder: &mut wgpu::CommandEncoder,
        source_hdr: &TextureView,
        exposure: &Buffer,
    ) -> &'a TextureView {
        let mip_count = self.settings.mip_levels as usize;

        if mip_count == 0 || self.mip_views.is_empty() {
            // Return the first mip view as a fallback
            return &self.mip_views[0];
        }
        if self.downsample_params.is_empty() {
            self.create_params(device);
        }

        // Downsample pass - progressively downsample from source to smallest mip
        for i in 0..mip_count {
            let source_view = if i == 0 {
                source_hdr
            } else {
                &self.mip_views[i - 1]
            };

            let params_buffer = &self.downsample_params[i];

            // Create bind group for this pass
            let bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("Bloom Downsample Bind Group {i}")),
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
                        resource: params_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: exposure.as_entire_binding(),
                    },
                ],
            });

            // Run downsample pass
            {
                let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(&format!("Bloom Downsample Pass {i}")),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.mip_views[i],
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

                render_pass.set_pipeline(&self.downsample_pipeline);
                render_pass.set_bind_group(0, &bind_group, &[]);
                render_pass.draw_counted(0..3, 0..1);
            }
        }

        // Upsample pass - progressively upsample from smallest mip back up
        for i in (0..mip_count - 1).rev() {
            let source_view = &self.mip_views[i + 1];

            let params_buffer = &self.upsample_params[i];

            // Create bind group for this pass
            let bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("Bloom Upsample Bind Group {i}")),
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
                        resource: params_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: exposure.as_entire_binding(),
                    },
                ],
            });

            // Run upsample pass (additive blend with target)
            {
                let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(&format!("Bloom Upsample Pass {i}")),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.mip_views[i],
                        resolve_target: None,
                        ops: wgpu::Operations {
                            // Load existing content to blend with
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                render_pass.set_pipeline(&self.upsample_pipeline);
                render_pass.set_bind_group(0, &bind_group, &[]);
                render_pass.draw_counted(0..3, 0..1);
            }
        }

        // Return the first mip (full bloom result at half resolution)
        &self.mip_views[0]
    }

    /// Returns the bloom result texture view.
    ///
    /// This is the texture that should be added to the final composite.
    /// The bloom texture is at half the source resolution.
    ///
    /// # Returns
    ///
    /// A reference to the bloom result texture view.
    #[must_use]
    pub fn result_view(&self) -> &TextureView {
        &self.mip_views[0]
    }

    /// Returns the bloom result texture view as an Arc for sharing with PassResources.
    ///
    /// This method is used by BloomPass to register its output with PassResources
    /// so that TonemapPass can consume it.
    ///
    /// # Returns
    ///
    /// An Arc-wrapped reference to the bloom result texture view.
    pub fn result_view_arc(&self) -> Arc<TextureView> {
        Arc::clone(&self.mip_views[0])
    }

    /// Returns the current bloom settings.
    #[must_use]
    pub fn settings(&self) -> &BloomSettings {
        &self.settings
    }

    /// Returns the bind group layout for bloom passes.
    ///
    /// This can be used if you want to create custom bind groups.
    #[must_use]
    pub fn bind_group_layout(&self) -> &BindGroupLayout {
        &self.bind_group_layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bloom_settings_default() {
        let settings = BloomSettings::default();
        assert_eq!(settings.threshold, 1.0);
        assert_eq!(settings.intensity, 0.04);
        assert_eq!(settings.knee, 0.0);
        assert_eq!(settings.mip_levels, DEFAULT_BLOOM_MIP_LEVELS);
    }

    #[test]
    fn test_bloom_settings_clone() {
        let settings = BloomSettings {
            threshold: 0.5,
            intensity: 2.0,
            knee: 0.2,
            mip_levels: 4,
        };
        let cloned = settings;
        assert_eq!(cloned.threshold, 0.5);
        assert_eq!(cloned.intensity, 2.0);
        assert_eq!(cloned.knee, 0.2);
        assert_eq!(cloned.mip_levels, 4);
    }

    #[test]
    fn test_bloom_params_size() {
        // Verify BloomParams is 32 bytes (two vec4s)
        assert_eq!(std::mem::size_of::<BloomParams>(), 32);
    }

    #[test]
    fn test_bloom_params_new() {
        let params = BloomParams::new(1.0, 0.1, [0.001, 0.002], 1.5, 2, true);
        assert_eq!(params.threshold_knee_texel[0], 1.0);
        assert_eq!(params.threshold_knee_texel[1], 0.1);
        assert_eq!(params.threshold_knee_texel[2], 0.001);
        assert_eq!(params.threshold_knee_texel[3], 0.002);
        assert_eq!(params.intensity_mip_first[0], 1.5);
        assert_eq!(params.intensity_mip_first[1], 2.0);
        assert_eq!(params.intensity_mip_first[2], 1.0); // is_first = true
    }

    #[test]
    fn test_bloom_params_not_first() {
        let params = BloomParams::new(1.0, 0.1, [0.001, 0.002], 1.0, 0, false);
        assert_eq!(params.intensity_mip_first[2], 0.0); // is_first = false
    }
}
