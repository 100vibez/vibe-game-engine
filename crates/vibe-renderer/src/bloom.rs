//! Bloom post-processing effect for HDR rendering.
//!
//! This module provides a physically-based bloom effect that creates a glowing
//! halo around bright areas in the scene. The implementation uses a multi-pass
//! progressive downsample/upsample approach after Jimenez (2014, SIGGRAPH course
//! Advances in Real-Time Rendering in Games), with no threshold by default (ADR-0126) and
//! with the width that the scene asks for (ADR-0177).
//!
//! # Algorithm
//!
//! 1. **Downsample Pass**: Progressively downsample all light (or, with a threshold, the
//!    light above it) using a 13-tap filter. Without temporal smoothing the first pass limits
//!    the light of a glint.
//!
//! 2. **Upsample Pass**: Starting from the smallest mip level, upsample with
//!    a 9-tap tent filter and add the next larger level, each with its weight. The weights
//!    add up to 1.
//!
//! 3. **Composite**: Before exposure and the tone curve, the tone mapping takes
//!    `mix(scene, glow, strength)`, so the glow adds no light. Under temporal smoothing it also
//!    has the light that the smoothing took from small bright things (REQ-RND-103).
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{BloomPipeline, BloomSettings};
//!
//! // Create bloom pipeline with default settings
//! let settings = BloomSettings::default();
//! let bloom = BloomPipeline::new(&device, width, height, &settings, true);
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
use wgpu::{BindGroupLayout, Buffer, Device, RenderPipeline, Sampler, Texture, TextureView};

use crate::pass::{KeptBindGroups, NodeContext, NodeError, PassResources};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass};

mod beside;
mod beside_pipelines;
mod settings;

pub use beside::GLOW_LISTS;
use beside::{Beside, Canvas};
use settings::{border, level_weights};
pub use settings::{BloomSettings, SceneBloom};

/// Embedded bloom shader source.
pub const BLOOM_SHADER: &str = include_str!("shaders/bloom.wgsl");

/// The most light, after the exposure, that four pixels beside each other have on average in
/// the glow when nothing smooths the picture over time. White is about 1. A glint on a thin
/// edge has thousands in one frame and nothing in the next; a lamp in the picture has less
/// than this (ADR-0177).
const LIGHT_LIMIT: f32 = 128.0;

/// The result of a pass, and what the target has times the blend constant.
const WEIGHTED_SUM: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One,
    dst_factor: wgpu::BlendFactor::Constant,
    operation: wgpu::BlendOperation::Add,
};

/// What a pass of bloom is told.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct BloomParams {
    /// Brightness below which light does not glow. 0 lets all light through.
    threshold: f32,
    /// Width of the soft start below the threshold.
    knee: f32,
    /// The most light that a sample has. 0 is no limit.
    limit: f32,
    /// What the pass multiplies its result by.
    weight: f32,
    /// Pixels around the picture that count, on each side.
    border: f32,
    /// Pixels inside the picture over which what is beside it takes over.
    inside: f32,
    _padding: [f32; 2],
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
/// lower resolutions: the first level, a quarter of the pixels, has most of the work.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::{BloomPipeline, BloomSettings};
///
/// // Create bloom pipeline
/// let settings = BloomSettings::default();
/// let mut bloom = BloomPipeline::new(&device, 1920, 1080, &settings, true);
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
    /// Parameters of each downsample pass. Made again after a change of the settings or size.
    downsample_params: Vec<Buffer>,
    /// Parameters of each upsample pass, by the level it draws.
    upsample_params: Vec<Buffer>,
    /// The weight of each level in the glow.
    weights: Vec<f32>,
    /// What glows beside the picture, when the settings have an edge.
    beside: Option<Beside>,
    /// Stands for it when they have none: black.
    nothing_beside: TextureView,
    /// The size that the textures were made for.
    canvas: Canvas,
    /// Current bloom settings.
    settings: BloomSettings,
    /// Whether the picture was smoothed over time before it gets here.
    smoothed: bool,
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
    /// * `smoothed` - Whether temporal smoothing has worked on the picture. Its alpha is then the
    ///   brightness that the picture lacks, and the glow gets it. Without the smoothing, the light
    ///   of a glint is limited in the glow
    ///
    /// # Returns
    ///
    /// A configured bloom pipeline ready for rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let settings = BloomSettings::default();
    /// let bloom = BloomPipeline::new(&device, 1920, 1080, &settings, true);
    /// ```
    #[must_use]
    pub fn new(
        device: &Device,
        width: u32,
        height: u32,
        settings: &BloomSettings,
        smoothed: bool,
    ) -> Self {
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
                // What glows beside the picture
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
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
        let shader_module = shader_module!(device, "bloom.wgsl", "Bloom Shader");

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
                    // The wider levels, and this one with its weight, the blend constant.
                    blend: Some(wgpu::BlendState {
                        color: WEIGHTED_SUM,
                        alpha: WEIGHTED_SUM,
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
            downsample_params: Vec::new(),
            upsample_params: Vec::new(),
            weights: level_weights(height, settings.width),
            beside: None,
            nothing_beside: beside::texture(device, (1, 1), wgpu::TextureFormat::Rgba16Float, 1),
            canvas: Canvas::default(),
            settings: *settings,
            smoothed,
            width,
            height,
        };
        pipeline.create_textures(device);
        pipeline
    }

    /// Creates intermediate textures for bloom mip chain.
    fn create_textures(&mut self, device: &Device) {
        self.canvas = self.wanted_canvas();
        if self.canvas.border == 0 {
            self.beside = None;
        } else if let Some(beside) = &mut self.beside {
            beside.fit(device, self.canvas);
        } else {
            self.beside = Some(Beside::new(device, self.canvas));
        }
        self.mip_textures.clear();
        self.mip_views.clear();
        self.downsample_params.clear();
        self.upsample_params.clear();

        let mip_count = self.weights.len();

        // Create textures for each mip level
        let (width, height) = self.canvas.wide();
        let mut mip_width = width / 2;
        let mut mip_height = height / 2;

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
                texture_binding_view_dimension: None,
            });

            let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()));

            self.mip_textures.push(texture);
            self.mip_views.push(view);

            mip_width /= 2;
            mip_height /= 2;
        }
    }

    /// The size that the settings and the picture ask for.
    fn wanted_canvas(&self) -> Canvas {
        Canvas {
            width: self.width,
            height: self.height,
            border: border(self.height, self.settings.edge),
        }
    }

    /// Makes the textures again when the settings ask for others.
    fn fit_textures(&mut self, device: &Device) {
        if self.mip_views.len() != self.weights.len() || self.canvas != self.wanted_canvas() {
            self.create_textures(device);
        }
    }

    /// Draws what glows beside the picture of this frame, for the next [`Self::render`].
    pub(crate) fn draw_beside(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
    ) -> Result<(), NodeError> {
        self.fit_textures(ctx.device);
        match &mut self.beside {
            Some(beside) => beside.draw(ctx, resources),
            None => Ok(()),
        }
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
            self.weights = level_weights(height, self.settings.width);
            self.create_textures(device);
        }
    }

    /// Takes new settings, and whether temporal smoothing has worked on the picture. A wider
    /// or narrower glow gets the textures that it needs with the next frame.
    pub fn update_settings(&mut self, settings: &BloomSettings, smoothed: bool) {
        if (self.settings, self.smoothed) == (*settings, smoothed) {
            return;
        }
        self.settings = *settings;
        self.smoothed = smoothed;
        self.weights = level_weights(self.height, settings.width);
        self.downsample_params.clear();
        self.upsample_params.clear();
    }

    /// Creates the parameters of each pass, which depend only on the settings and the size.
    /// Each pass has a buffer of its own, as they all run in one submission.
    #[allow(clippy::cast_precision_loss)]
    fn create_params(&mut self, device: &Device) {
        let canvas = self.wanted_canvas();
        let first = BloomParams {
            border: canvas.border as f32,
            inside: canvas.inside() as f32,
            _padding: [0.0; 2],
            threshold: self.settings.threshold,
            knee: self.settings.knee,
            limit: if self.smoothed { 0.0 } else { LIGHT_LIMIT },
            weight: 1.0,
        };
        let plain = |weight| BloomParams {
            weight,
            ..BloomParams::default()
        };
        let levels = self.weights.len();
        let down = (0..levels).map(|level| if level == 0 { first } else { plain(1.0) });
        self.downsample_params = down.map(|p| create_params_buffer(device, &p)).collect();
        // The widest level has no target to be weighed in, so its first reader weighs it.
        let up = self.weights.iter().skip(1).enumerate();
        let up = up.map(|(target, weight)| if target + 2 == levels { *weight } else { 1.0 });
        self.upsample_params = up
            .map(|weight| create_params_buffer(device, &plain(weight)))
            .collect();
    }

    /// What a pass reads: its source, its parameters and the exposure.
    fn bind_group(
        &self,
        groups: &mut KeptBindGroups,
        label: &str,
        (source, params, exposure): (&TextureView, &Buffer, &Buffer),
    ) -> wgpu::BindGroup {
        let beside = self.beside.as_ref().map(Beside::view);
        let beside = beside.unwrap_or(&self.nothing_beside);
        let resources = [
            wgpu::BindingResource::TextureView(source),
            wgpu::BindingResource::Sampler(&self.sampler),
            params.as_entire_binding(),
            exposure.as_entire_binding(),
            wgpu::BindingResource::TextureView(beside),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.bind_group_layout,
            entries: &entries,
        })
    }

    /// Renders the bloom effect.
    ///
    /// Takes an HDR source texture and produces a bloom texture that should
    /// be added to the final composite.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `groups` - The bind groups that the pass keeps
    /// * `encoder` - Command encoder for recording render passes
    /// * `source_hdr` - The source HDR texture view
    ///
    /// # Returns
    ///
    /// A reference to the bloom result texture view at the first mip level.
    pub(crate) fn render<'a>(
        &'a mut self,
        device: &Device,
        groups: &mut KeptBindGroups,
        encoder: &mut wgpu::CommandEncoder,
        source_hdr: &TextureView,
        exposure: &Buffer,
    ) -> &'a TextureView {
        let mip_count = self.weights.len();
        self.fit_textures(device);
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

            let label = format!("Bloom Downsample Bind Group {i}");
            let inputs = (source_view, params_buffer, exposure);
            let bind_group = self.bind_group(groups, &label, inputs);

            // Run downsample pass
            {
                let mut render_pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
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
            let source_view = self.mip_views[i + 1].as_ref();

            let params_buffer = &self.upsample_params[i];

            let label = format!("Bloom Upsample Bind Group {i}");
            let inputs = (source_view, params_buffer, exposure);
            let bind_group = self.bind_group(groups, &label, inputs);

            // Run upsample pass (added to the target, which gets its weight)
            {
                let mut render_pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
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

                let weight = f64::from(self.weights[i]);
                render_pass.set_blend_constant(wgpu::Color {
                    r: weight,
                    g: weight,
                    b: weight,
                    a: weight,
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
mod tests;
