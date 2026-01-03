//! Temporal Anti-Aliasing (TAA) implementation for Vibe.
//!
//! This module provides a high-quality temporal anti-aliasing solution that uses
//! multiple frames to reduce aliasing artifacts. TAA works by accumulating samples
//! over time with sub-pixel jittering of the camera projection.
//!
//! # Algorithm Overview
//!
//! 1. **Jittering**: Apply sub-pixel offset to the projection matrix using Halton sequence
//! 2. **Motion Vectors**: Calculate per-pixel screen-space motion from velocity buffer
//! 3. **History Reprojection**: Sample previous frame at motion-adjusted coordinates
//! 4. **Neighborhood Clamping**: Clamp history to current frame's local color neighborhood
//! 5. **Temporal Blending**: Blend current frame with clamped history
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{TaaPipeline, TaaSettings};
//!
//! // Create TAA pipeline with default settings
//! let settings = TaaSettings::default();
//! let taa = TaaPipeline::new(&device, width, height, &settings);
//!
//! // Each frame:
//! // 1. Apply jitter to camera projection
//! let jitter = taa.get_jitter_offset(frame_count);
//! apply_jitter_to_projection(&mut proj, jitter, width, height);
//!
//! // 2. Render scene with motion vectors
//! // 3. Apply TAA resolve
//! taa.render(&device, &mut encoder, &queue, &current_frame, &motion_vectors);
//! ```
//!
//! # Pipeline Flow
//!
//! TAA operates in HDR space before tonemapping:
//! ```text
//! HDR Scene -> TAA Resolve -> Bloom -> Tonemapping -> FXAA -> Output
//! ```
//!
//! # References
//!
//! - [High Quality Temporal Supersampling (Unreal Engine)](https://de45xmedrsdbp.cloudfront.net/Resources/files/TemporalAA_small-59732822.pdf)
//! - [A Survey of Temporal Antialiasing Techniques](https://www.elopezr.com/temporal-aa-and-the-quest-for-the-holy-trail/)

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use serde::{Deserialize, Serialize};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, ColorTargetState, Device, FragmentState,
    MultisampleState, PrimitiveState, Queue, RenderPipeline, Sampler, Texture, TextureView,
    VertexState,
};

use crate::{hdr_target::HDR_TEXTURE_FORMAT, shader};

/// Embedded TAA shader source.
pub const TAA_SHADER: &str = include_str!("shaders/taa.wgsl");

/// Default number of jitter samples (Halton sequence length).
pub const DEFAULT_JITTER_SAMPLES: u32 = 8;

/// Default feedback factor (history weight) for temporal blending.
/// 0.9 = 90% history, 10% current frame. Higher = more temporal stability, slower convergence.
pub const DEFAULT_FEEDBACK_FACTOR: f32 = 0.9;

/// Default variance gamma for variance clipping.
/// Higher values = more permissive clamping = more history preserved = potentially more ghosting.
/// Lower values = tighter clamping = less ghosting = potentially more flickering.
pub const DEFAULT_VARIANCE_GAMMA: f32 = 1.25;

/// Default velocity rejection threshold.
pub const DEFAULT_VELOCITY_REJECTION: f32 = 0.01;

/// TAA configuration settings.
///
/// These settings control the behavior of the temporal anti-aliasing algorithm.
///
/// # Default Values
///
/// - `enabled`: true
/// - `jitter_samples`: 8 (Halton 2,3 sequence)
/// - `feedback_factor`: 0.9 (90% history weight)
/// - `variance_gamma`: 1.25 (variance clipping permissiveness)
///
/// # Customization
///
/// - Higher `feedback_factor` = smoother result, more ghosting on fast motion
/// - Lower `feedback_factor` = sharper result, more visible jitter
/// - Higher `variance_gamma` = more history preserved, potentially more ghosting
/// - Lower `variance_gamma` = tighter clamping, less ghosting but more flickering
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaaSettings {
    /// Whether TAA is enabled.
    pub enabled: bool,
    /// Number of jitter samples in the Halton sequence.
    /// Common values: 8, 16, 32.
    pub jitter_samples: u32,
    /// History weight for temporal blending (0.0 to 1.0).
    /// Higher values weight history more heavily, reducing noise but increasing ghosting.
    pub feedback_factor: f32,
    /// Variance clip gamma for neighborhood clamping (typically 1.0-2.0).
    /// Higher = more permissive = more history preserved = potentially more ghosting.
    /// Lower = tighter clamping = less ghosting = potentially more flickering.
    pub variance_gamma: f32,
}

impl Default for TaaSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            jitter_samples: DEFAULT_JITTER_SAMPLES,
            feedback_factor: DEFAULT_FEEDBACK_FACTOR,
            variance_gamma: DEFAULT_VARIANCE_GAMMA,
        }
    }
}

impl TaaSettings {
    /// Creates TAA settings with the effect disabled.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }

    /// Creates TAA settings optimized for quality.
    /// Uses more jitter samples and higher feedback for smoother results.
    #[must_use]
    pub fn quality() -> Self {
        Self {
            enabled: true,
            jitter_samples: 16,
            feedback_factor: 0.95,
            variance_gamma: 1.5, // More permissive for quality
        }
    }

    /// Creates TAA settings optimized for performance.
    /// Uses fewer jitter samples and lower feedback.
    #[must_use]
    pub fn performance() -> Self {
        Self {
            enabled: true,
            jitter_samples: 4,
            feedback_factor: 0.85,
            variance_gamma: 1.0, // Tighter for less ghosting
        }
    }

    /// Sets whether TAA is enabled.
    #[must_use]
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the number of jitter samples.
    #[must_use]
    pub fn with_jitter_samples(mut self, samples: u32) -> Self {
        self.jitter_samples = samples.max(1);
        self
    }

    /// Sets the feedback factor.
    #[must_use]
    pub fn with_feedback_factor(mut self, factor: f32) -> Self {
        self.feedback_factor = factor.clamp(0.0, 1.0);
        self
    }

    /// Sets the variance gamma for neighborhood clamping.
    #[must_use]
    pub fn with_variance_gamma(mut self, gamma: f32) -> Self {
        self.variance_gamma = gamma.clamp(0.5, 3.0);
        self
    }
}

/// TAA uniform parameters for GPU.
///
/// This struct is passed to the shader via a uniform buffer.
///
/// # Memory Layout
/// - Total size: 16 bytes (one vec4)
/// - Alignment: 16 bytes (vec4 alignment)
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct TaaParams {
    /// Reciprocal of screen resolution (1.0 / width, 1.0 / height).
    pub texel_size: [f32; 2],
    /// History weight for temporal blending (0.0-1.0).
    /// Higher = more history = more stable but slower convergence.
    pub feedback_factor: f32,
    /// Variance clip gamma (typically 1.0-1.5).
    /// Higher = more permissive = more history preserved.
    pub variance_gamma: f32,
}

impl TaaParams {
    /// Creates TAA params from settings and screen dimensions.
    pub fn new(settings: &TaaSettings, width: u32, height: u32) -> Self {
        Self {
            texel_size: [1.0 / width as f32, 1.0 / height as f32],
            feedback_factor: settings.feedback_factor,
            variance_gamma: settings.variance_gamma,
        }
    }
}

impl Default for TaaParams {
    fn default() -> Self {
        Self {
            texel_size: [1.0 / 1920.0, 1.0 / 1080.0],
            feedback_factor: DEFAULT_FEEDBACK_FACTOR,
            variance_gamma: DEFAULT_VARIANCE_GAMMA,
        }
    }
}

/// Extended camera uniform for TAA-enabled rendering.
///
/// This struct extends the standard PBR camera uniform with additional fields
/// needed for TAA motion vector generation:
/// - Previous frame's view-projection matrix for temporal reprojection
/// - Current jitter offset for sub-pixel sampling
///
/// # Memory Layout
/// - Total size: 288 bytes (18 x vec4)
/// - Alignment: 16 bytes (mat4x4 alignment)
///
/// # Usage
///
/// Use this instead of `CameraUniformPbr` when TAA is enabled.
/// The previous view-projection matrix should be updated each frame
/// before rendering to enable proper motion vector calculation.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct TaaCameraUniform {
    /// View matrix (world to camera space).
    pub view: [[f32; 4]; 4],
    /// Projection matrix (camera to clip space) with jitter applied.
    pub projection: [[f32; 4]; 4],
    /// Combined view-projection matrix with jitter.
    pub view_proj: [[f32; 4]; 4],
    /// Previous frame's view-projection matrix (without jitter, for motion vectors).
    pub prev_view_proj: [[f32; 4]; 4],
    /// Camera position in world space (xyz) with padding (w).
    pub camera_position: [f32; 4],
    /// Current jitter offset in pixels (x, y) with padding (z, w).
    pub jitter: [f32; 4],
}

impl TaaCameraUniform {
    /// Creates a new TAA camera uniform with identity matrices.
    #[must_use]
    pub fn new() -> Self {
        Self {
            view: glam::Mat4::IDENTITY.to_cols_array_2d(),
            projection: glam::Mat4::IDENTITY.to_cols_array_2d(),
            view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            prev_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            camera_position: [0.0, 0.0, 0.0, 1.0],
            jitter: [0.0, 0.0, 0.0, 0.0],
        }
    }

    /// Creates a TAA camera uniform from matrices, position, and jitter.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix (without jitter)
    /// * `prev_view_proj` - Previous frame's view-projection matrix
    /// * `position` - The camera's world-space position
    /// * `jitter` - The current jitter offset in pixels
    /// * `width` - Screen width in pixels (for jitter conversion)
    /// * `height` - Screen height in pixels (for jitter conversion)
    #[must_use]
    pub fn from_matrices(
        view: glam::Mat4,
        projection: glam::Mat4,
        prev_view_proj: glam::Mat4,
        position: glam::Vec3,
        jitter: [f32; 2],
        width: f32,
        height: f32,
    ) -> Self {
        // Apply jitter to projection matrix
        let mut jittered_proj = projection;
        apply_jitter_to_projection(&mut jittered_proj, jitter, width, height);

        let view_proj = jittered_proj * view;

        Self {
            view: view.to_cols_array_2d(),
            projection: jittered_proj.to_cols_array_2d(),
            view_proj: view_proj.to_cols_array_2d(),
            prev_view_proj: prev_view_proj.to_cols_array_2d(),
            camera_position: [position.x, position.y, position.z, 1.0],
            jitter: [jitter[0], jitter[1], 0.0, 0.0],
        }
    }

    /// Updates the camera uniform for a new frame.
    ///
    /// This method stores the current view_proj as prev_view_proj before updating.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix (without jitter)
    /// * `position` - The camera's world-space position
    /// * `jitter` - The current jitter offset in pixels
    /// * `width` - Screen width in pixels
    /// * `height` - Screen height in pixels
    pub fn update(
        &mut self,
        view: glam::Mat4,
        projection: glam::Mat4,
        position: glam::Vec3,
        jitter: [f32; 2],
        width: f32,
        height: f32,
    ) {
        // Store current view_proj as previous (the jittered matrix from last frame)
        // This is what was used to render the previous frame
        self.prev_view_proj = self.view_proj;

        // Apply jitter to new projection matrix
        let mut jittered_proj = projection;
        apply_jitter_to_projection(&mut jittered_proj, jitter, width, height);

        let view_proj = jittered_proj * view;

        self.view = view.to_cols_array_2d();
        self.projection = jittered_proj.to_cols_array_2d();
        self.view_proj = view_proj.to_cols_array_2d();
        self.camera_position = [position.x, position.y, position.z, 1.0];
        self.jitter = [jitter[0], jitter[1], 0.0, 0.0];
    }

    /// Updates the camera uniform with explicit previous view-projection.
    ///
    /// Use this when you have direct control over the previous frame's matrix.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix (without jitter)
    /// * `prev_view_proj` - Previous frame's view-projection matrix
    /// * `position` - The camera's world-space position
    /// * `jitter` - The current jitter offset in pixels
    /// * `width` - Screen width in pixels
    /// * `height` - Screen height in pixels
    pub fn update_with_prev(
        &mut self,
        view: glam::Mat4,
        projection: glam::Mat4,
        prev_view_proj: glam::Mat4,
        position: glam::Vec3,
        jitter: [f32; 2],
        width: f32,
        height: f32,
    ) {
        // Apply jitter to projection matrix
        let mut jittered_proj = projection;
        apply_jitter_to_projection(&mut jittered_proj, jitter, width, height);

        let view_proj = jittered_proj * view;

        self.view = view.to_cols_array_2d();
        self.projection = jittered_proj.to_cols_array_2d();
        self.view_proj = view_proj.to_cols_array_2d();
        self.prev_view_proj = prev_view_proj.to_cols_array_2d();
        self.camera_position = [position.x, position.y, position.z, 1.0];
        self.jitter = [jitter[0], jitter[1], 0.0, 0.0];
    }
}

impl Default for TaaCameraUniform {
    fn default() -> Self {
        Self::new()
    }
}

/// Generates a Halton sequence value for low-discrepancy sampling.
///
/// The Halton sequence provides well-distributed samples that minimize
/// clustering, making it ideal for temporal jittering.
///
/// # Arguments
///
/// * `index` - The sample index (1-based)
/// * `base` - The prime number base (2 and 3 are commonly used)
///
/// # Returns
///
/// A value in the range [0, 1).
#[inline]
pub fn halton(index: u32, base: u32) -> f32 {
    let mut f = 1.0;
    let mut r = 0.0;
    let mut i = index;
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}

/// Generates a 2D jitter offset using Halton(2,3) sequence.
///
/// Returns an offset in the range [-0.5, 0.5] for each axis.
///
/// # Arguments
///
/// * `frame` - The current frame number
/// * `num_samples` - Total number of samples in the sequence
///
/// # Returns
///
/// A 2D jitter offset in pixels.
#[inline]
pub fn get_jitter_offset(frame: u32, num_samples: u32) -> [f32; 2] {
    let idx = (frame % num_samples) + 1; // Halton is 1-indexed
    [halton(idx, 2) - 0.5, halton(idx, 3) - 0.5]
}

/// Applies jitter offset to a projection matrix.
///
/// This modifies the projection matrix to offset the rendered image by a
/// sub-pixel amount, enabling temporal supersampling.
///
/// # Arguments
///
/// * `proj` - The projection matrix to modify (modified in place)
/// * `jitter` - The jitter offset in pixels
/// * `width` - Screen width in pixels
/// * `height` - Screen height in pixels
///
/// # Example
///
/// ```ignore
/// let jitter = get_jitter_offset(frame, 8);
/// let mut proj = camera.projection_matrix();
/// apply_jitter_to_projection(&mut proj, jitter, width as f32, height as f32);
/// ```
pub fn apply_jitter_to_projection(proj: &mut Mat4, jitter: [f32; 2], width: f32, height: f32) {
    // Convert pixel offset to NDC (-1 to 1 range)
    let jitter_x = jitter[0] * 2.0 / width;
    let jitter_y = jitter[1] * 2.0 / height;

    // For a perspective projection matrix (column-major):
    //   clip.x = cols[0][0] * x + cols[2][0] * z
    //   clip.y = cols[1][1] * y + cols[2][1] * z
    //   clip.w = cols[2][3] * z = -z
    //
    // After perspective divide: ndc.x = clip.x / clip.w
    //
    // To add sub-pixel jitter in NDC space, we modify cols[2][0] and cols[2][1]:
    //   clip.x' = clip.x + jitter_x * z
    //   ndc.x' = (clip.x + jitter_x * z) / (-z) = ndc.x - jitter_x
    //
    // So we add the jitter to the 3rd column (index 2) of the projection matrix.
    let cols = proj.to_cols_array_2d();
    let mut new_cols = cols;
    new_cols[2][0] += jitter_x;
    new_cols[2][1] += jitter_y;
    *proj = Mat4::from_cols_array_2d(&new_cols);
}

/// TAA render pipeline.
///
/// This pipeline implements temporal anti-aliasing using history accumulation
/// with motion vector reprojection and neighborhood clamping.
///
/// # Bind Group Layout
///
/// - Group 0, Binding 0: Current frame texture (texture_2d<f32>)
/// - Group 0, Binding 1: History frame texture (texture_2d<f32>)
/// - Group 0, Binding 2: Motion vectors texture (texture_2d<f32>)
/// - Group 0, Binding 3: Linear sampler
/// - Group 0, Binding 4: TAA params uniform buffer
///
/// # Usage
///
/// ```ignore
/// // Create pipeline once at initialization
/// let taa = TaaPipeline::new(&device, width, height, &TaaSettings::default());
///
/// // Each frame:
/// // 1. Get jitter and apply to projection matrix
/// let jitter = taa.get_jitter_offset(frame_count);
///
/// // 2. Render scene (current frame goes to taa.current_view())
///
/// // 3. Apply TAA resolve
/// taa.render(&device, &mut encoder, &queue, &current_frame, &motion_vectors);
///
/// // 4. Use taa.output_view() as input to next post-process stage
/// ```
pub struct TaaPipeline {
    /// The compiled render pipeline.
    pub pipeline: RenderPipeline,
    /// Bind group layout for TAA pass.
    pub bind_group_layout: BindGroupLayout,
    /// History buffer textures (ping-pong).
    history_textures: [Texture; 2],
    /// History buffer texture views.
    history_views: [TextureView; 2],
    /// Current history buffer index (0 or 1).
    current_history: usize,
    /// Motion vectors texture.
    motion_texture: Texture,
    /// Motion vectors texture view.
    motion_view: TextureView,
    /// Linear sampler for texture sampling.
    pub sampler: Sampler,
    /// Uniform buffer for TAA parameters.
    pub params_buffer: Buffer,
    /// Current TAA settings.
    pub settings: TaaSettings,
    /// Jitter sequence index.
    jitter_index: u32,
    /// Pre-computed jitter sequence.
    jitter_sequence: Vec<[f32; 2]>,
    /// Current width.
    width: u32,
    /// Current height.
    height: u32,
}

impl TaaPipeline {
    /// Creates a new TAA render pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue (for initializing textures)
    /// * `width` - Initial render target width
    /// * `height` - Initial render target height
    /// * `settings` - TAA configuration settings
    ///
    /// # Returns
    ///
    /// A configured TAA pipeline ready for rendering.
    pub fn new(device: &Device, queue: &Queue, width: u32, height: u32, settings: &TaaSettings) -> Self {
        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("TAA Bind Group Layout"),
            entries: &[
                // Current frame texture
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
                // History frame texture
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
                // Motion vectors texture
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
                // Sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // TAA params uniform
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

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("TAA Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            immediate_size: 0,
        });

        // Compile the TAA shader
        let shader_module = shader::create_shader_module(device, TAA_SHADER, "TAA Shader");

        // Create the render pipeline
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("TAA Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[], // Full-screen triangle generated in shader
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: HDR_TEXTURE_FORMAT, // TAA operates in HDR space
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None, // Don't cull - rendering full-screen triangle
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

        // Create linear sampler
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("TAA Sampler"),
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
        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("TAA Params Buffer"),
            size: std::mem::size_of::<TaaParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create history textures (ping-pong buffers)
        let history_textures = [
            Self::create_history_texture(device, width, height, 0),
            Self::create_history_texture(device, width, height, 1),
        ];
        let history_views = [
            history_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            history_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Create motion vectors texture and initialize to zero
        // (zero motion = sample history at same UV, correct for static scenes)
        let motion_texture = Self::create_motion_texture(device, width, height);
        Self::clear_motion_texture(queue, &motion_texture, width, height);
        let motion_view = motion_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Pre-compute jitter sequence
        let jitter_sequence: Vec<[f32; 2]> = (0..settings.jitter_samples)
            .map(|i| get_jitter_offset(i, settings.jitter_samples))
            .collect();

        Self {
            pipeline,
            bind_group_layout,
            history_textures,
            history_views,
            current_history: 0,
            motion_texture,
            motion_view,
            sampler,
            params_buffer,
            settings: *settings,
            jitter_index: 0,
            jitter_sequence,
            width,
            height,
        }
    }

    /// Creates a history texture for TAA accumulation.
    fn create_history_texture(device: &Device, width: u32, height: u32, index: usize) -> Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&format!("TAA History Texture {}", index)),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    /// Creates a motion vectors texture.
    fn create_motion_texture(device: &Device, width: u32, height: u32) -> Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("TAA Motion Vectors Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg16Float, // 2D motion vectors
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST, // Allow clearing to zero
            view_formats: &[],
        })
    }

    /// Clears the motion vectors texture to zero.
    ///
    /// This should be called when no motion vectors are available (static scene).
    /// Zero motion vectors mean history is sampled at the same UV.
    fn clear_motion_texture(queue: &Queue, texture: &Texture, width: u32, height: u32) {
        // Rg16Float = 4 bytes per pixel (2 x f16)
        let bytes_per_pixel = 4u32;
        let row_bytes = width * bytes_per_pixel;
        // WebGPU requires rows to be aligned to 256 bytes
        let aligned_row_bytes = (row_bytes + 255) & !255;
        let total_size = (aligned_row_bytes * height) as usize;

        // Create zero-filled buffer
        let zeros = vec![0u8; total_size];

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &zeros,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(aligned_row_bytes),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Resizes the TAA pipeline for a new render target size.
    ///
    /// Call this when the window or render target is resized.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue (for initializing textures)
    /// * `width` - New render target width
    /// * `height` - New render target height
    pub fn resize(&mut self, device: &Device, queue: &Queue, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        if self.width == width && self.height == height {
            return;
        }

        self.width = width;
        self.height = height;

        // Recreate history textures
        self.history_textures = [
            Self::create_history_texture(device, width, height, 0),
            Self::create_history_texture(device, width, height, 1),
        ];
        self.history_views = [
            self.history_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.history_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Recreate motion texture and initialize to zero
        self.motion_texture = Self::create_motion_texture(device, width, height);
        Self::clear_motion_texture(queue, &self.motion_texture, width, height);
        self.motion_view = self.motion_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Reset history index on resize (history is invalidated)
        self.current_history = 0;
        self.jitter_index = 0;
    }

    /// Returns the current jitter offset for camera projection.
    ///
    /// Call this at the start of each frame before rendering the scene.
    /// The returned offset should be applied to the projection matrix.
    ///
    /// # Returns
    ///
    /// A 2D jitter offset in pixels (range [-0.5, 0.5]).
    #[must_use]
    pub fn get_current_jitter(&self) -> [f32; 2] {
        if self.settings.enabled {
            self.jitter_sequence[self.jitter_index as usize % self.jitter_sequence.len()]
        } else {
            [0.0, 0.0]
        }
    }

    /// Returns the motion vectors texture view.
    ///
    /// The PBR shader should write motion vectors to this texture.
    #[must_use]
    pub fn motion_view(&self) -> &TextureView {
        &self.motion_view
    }

    /// Returns the output (resolved) texture view.
    ///
    /// This is the TAA result that should be passed to the next post-process stage.
    #[must_use]
    pub fn output_view(&self) -> &TextureView {
        // The output is written to the "other" history buffer
        &self.history_views[(self.current_history + 1) % 2]
    }

    /// Returns the history texture view that will be read during resolve.
    #[must_use]
    pub fn history_read_view(&self) -> &TextureView {
        &self.history_views[self.current_history]
    }

    /// Returns the history texture view that will be written during resolve.
    #[must_use]
    pub fn history_write_view(&self) -> &TextureView {
        &self.history_views[(self.current_history + 1) % 2]
    }

    /// Updates the TAA settings.
    pub fn update_settings(&mut self, settings: TaaSettings) {
        // Regenerate jitter sequence if sample count changed
        if settings.jitter_samples != self.settings.jitter_samples {
            self.jitter_sequence = (0..settings.jitter_samples)
                .map(|i| get_jitter_offset(i, settings.jitter_samples))
                .collect();
        }
        self.settings = settings;
    }

    /// Creates a bind group for TAA rendering.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `current_frame` - The current frame's HDR texture view
    /// * `motion_view` - The motion vectors texture view (optional, uses internal if None)
    ///
    /// # Returns
    ///
    /// A bind group configured for TAA rendering.
    pub fn create_bind_group(
        &self,
        device: &Device,
        current_frame: &TextureView,
        motion_view: Option<&TextureView>,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("TAA Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(current_frame),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(self.history_read_view()),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        motion_view.unwrap_or(&self.motion_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.params_buffer.as_entire_binding(),
                },
            ],
        })
    }

    /// Renders TAA resolve pass.
    ///
    /// Takes the current HDR frame and motion vectors, blends with history,
    /// and produces a temporally anti-aliased result.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `encoder` - Command encoder for recording render passes
    /// * `queue` - The WebGPU queue for buffer updates
    /// * `current_frame` - The current frame's HDR texture view
    /// * `motion_view` - The motion vectors texture view (optional, uses internal if None)
    ///
    /// # Returns
    ///
    /// A reference to the resolved output texture view.
    pub fn render<'a>(
        &'a mut self,
        device: &Device,
        encoder: &mut wgpu::CommandEncoder,
        queue: &Queue,
        current_frame: &TextureView,
        motion_view: Option<&TextureView>,
    ) -> &'a TextureView {
        if !self.settings.enabled {
            // TAA disabled - just return current frame
            // Note: In practice, caller should check settings.enabled
            return &self.history_views[0];
        }

        // Update params buffer
        let params = TaaParams::new(&self.settings, self.width, self.height);
        queue.write_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));

        // Create bind group
        let bind_group = self.create_bind_group(device, current_frame, motion_view);

        // Get output (write) view
        let output_view = &self.history_views[(self.current_history + 1) % 2];

        // Begin render pass
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("TAA Resolve Pass"),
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
            render_pass.set_bind_group(0, &bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }

        // Swap history buffers for next frame
        self.current_history = (self.current_history + 1) % 2;

        // Advance jitter index
        self.jitter_index = (self.jitter_index + 1) % self.settings.jitter_samples;

        // Return the output view (which is now the "read" view for next frame)
        &self.history_views[self.current_history]
    }

    /// Returns the current width.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the current height.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns the current settings.
    #[must_use]
    pub fn settings(&self) -> &TaaSettings {
        &self.settings
    }

    /// Returns whether TAA is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.settings.enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_halton_sequence() {
        // Halton(1, 2) = 1/2 = 0.5
        assert!((halton(1, 2) - 0.5).abs() < 0.0001);
        // Halton(2, 2) = 1/4 = 0.25
        assert!((halton(2, 2) - 0.25).abs() < 0.0001);
        // Halton(3, 2) = 1/2 + 1/4 = 0.75
        assert!((halton(3, 2) - 0.75).abs() < 0.0001);

        // Halton(1, 3) = 1/3 ~ 0.333
        assert!((halton(1, 3) - 1.0 / 3.0).abs() < 0.0001);
        // Halton(2, 3) = 2/3 ~ 0.667
        assert!((halton(2, 3) - 2.0 / 3.0).abs() < 0.0001);
    }

    #[test]
    fn test_jitter_offset_range() {
        for i in 0..16 {
            let jitter = get_jitter_offset(i, 8);
            assert!(jitter[0] >= -0.5 && jitter[0] < 0.5);
            assert!(jitter[1] >= -0.5 && jitter[1] < 0.5);
        }
    }

    #[test]
    fn test_taa_settings_default() {
        let settings = TaaSettings::default();
        assert!(settings.enabled);
        assert_eq!(settings.jitter_samples, DEFAULT_JITTER_SAMPLES);
        assert!((settings.feedback_factor - DEFAULT_FEEDBACK_FACTOR).abs() < 0.001);
        assert!((settings.variance_gamma - DEFAULT_VARIANCE_GAMMA).abs() < 0.001);
    }

    #[test]
    fn test_taa_settings_disabled() {
        let settings = TaaSettings::disabled();
        assert!(!settings.enabled);
    }

    #[test]
    fn test_taa_settings_quality() {
        let settings = TaaSettings::quality();
        assert!(settings.enabled);
        assert_eq!(settings.jitter_samples, 16);
        assert!(settings.feedback_factor > DEFAULT_FEEDBACK_FACTOR);
    }

    #[test]
    fn test_taa_settings_performance() {
        let settings = TaaSettings::performance();
        assert!(settings.enabled);
        assert_eq!(settings.jitter_samples, 4);
        assert!(settings.feedback_factor < DEFAULT_FEEDBACK_FACTOR);
    }

    #[test]
    fn test_taa_settings_builder() {
        let settings = TaaSettings::default()
            .with_enabled(false)
            .with_jitter_samples(16)
            .with_feedback_factor(0.95)
            .with_variance_gamma(1.5);

        assert!(!settings.enabled);
        assert_eq!(settings.jitter_samples, 16);
        assert!((settings.feedback_factor - 0.95).abs() < 0.001);
        assert!((settings.variance_gamma - 1.5).abs() < 0.001);
    }

    #[test]
    fn test_taa_settings_clamping() {
        let settings = TaaSettings::default()
            .with_jitter_samples(0) // Should be clamped to 1
            .with_feedback_factor(2.0) // Should be clamped to 1.0
            .with_variance_gamma(0.1); // Should be clamped to 0.5

        assert_eq!(settings.jitter_samples, 1);
        assert!((settings.feedback_factor - 1.0).abs() < 0.001);
        assert!((settings.variance_gamma - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_taa_params_size() {
        // Should be 16 bytes (one vec4 worth of data)
        assert_eq!(std::mem::size_of::<TaaParams>(), 16);
    }

    #[test]
    fn test_taa_params_new() {
        let settings = TaaSettings::default();
        let params = TaaParams::new(&settings, 1920, 1080);

        assert!((params.feedback_factor - DEFAULT_FEEDBACK_FACTOR).abs() < 0.001);
        assert!((params.variance_gamma - DEFAULT_VARIANCE_GAMMA).abs() < 0.001);
        assert!((params.texel_size[0] - 1.0 / 1920.0).abs() < 0.00001);
        assert!((params.texel_size[1] - 1.0 / 1080.0).abs() < 0.00001);
    }

    #[test]
    fn test_apply_jitter_to_projection() {
        let mut proj = Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let original = proj;

        apply_jitter_to_projection(&mut proj, [0.0, 0.0], 1920.0, 1080.0);

        // Zero jitter should not change the matrix (within floating point precision)
        for i in 0..4 {
            for j in 0..4 {
                assert!(
                    (proj.col(i)[j] - original.col(i)[j]).abs() < 0.0001,
                    "Matrix changed with zero jitter at ({}, {})",
                    i,
                    j
                );
            }
        }
    }

    #[test]
    fn test_apply_jitter_to_projection_modifies_z_column() {
        let mut proj = Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let original_z = proj.col(2);

        apply_jitter_to_projection(&mut proj, [0.5, 0.5], 1920.0, 1080.0);

        // Column 2 (z-column) should be modified for perspective jitter
        let new_z = proj.col(2);
        assert!((new_z[0] - original_z[0]).abs() > 0.0001, "col2[0] should change");
        assert!((new_z[1] - original_z[1]).abs() > 0.0001, "col2[1] should change");
    }

    #[test]
    fn test_taa_settings_serialization() {
        let settings = TaaSettings::default()
            .with_jitter_samples(16)
            .with_feedback_factor(0.92);

        let json = serde_json::to_string(&settings).expect("Failed to serialize");
        let deserialized: TaaSettings =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(settings, deserialized);
    }

    #[test]
    fn test_taa_camera_uniform_size() {
        // 4 mat4x4 (4 * 64 = 256) + 2 vec4 (2 * 16 = 32) = 288 bytes
        assert_eq!(std::mem::size_of::<TaaCameraUniform>(), 288);
    }

    #[test]
    fn test_taa_camera_uniform_default() {
        let uniform = TaaCameraUniform::default();
        assert_eq!(uniform.view, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.projection, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.view_proj, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.prev_view_proj, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.camera_position, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(uniform.jitter, [0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn test_taa_camera_uniform_from_matrices() {
        let view = glam::Mat4::look_at_rh(
            glam::Vec3::new(0.0, 5.0, 10.0),
            glam::Vec3::ZERO,
            glam::Vec3::Y,
        );
        let projection = glam::Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let prev_view_proj = projection * view;
        let position = glam::Vec3::new(0.0, 5.0, 10.0);
        let jitter = [0.25, -0.125];

        let uniform = TaaCameraUniform::from_matrices(
            view,
            projection,
            prev_view_proj,
            position,
            jitter,
            1920.0,
            1080.0,
        );

        assert_eq!(uniform.view, view.to_cols_array_2d());
        assert_eq!(uniform.prev_view_proj, prev_view_proj.to_cols_array_2d());
        assert_eq!(uniform.camera_position, [0.0, 5.0, 10.0, 1.0]);
        assert!((uniform.jitter[0] - 0.25).abs() < 0.001);
        assert!((uniform.jitter[1] - -0.125).abs() < 0.001);
    }
}
