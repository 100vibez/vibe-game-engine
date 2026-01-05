//! TAA render pipeline implementation.
//!
//! This module contains the [`TaaPipeline`] struct which implements temporal
//! anti-aliasing using history accumulation with motion vector reprojection
//! and neighborhood clamping.

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, Device, Queue, Sampler, Texture, TextureView,
};

use crate::shader;

use super::jitter::get_jitter_offset;
use super::resources::{
    clear_motion_texture, clear_texture_r32, clear_texture_r8, clear_texture_rgba16,
    create_depth_texture, create_history_texture, create_moments_texture, create_motion_texture,
    create_normal_texture, create_point_sampler, create_reactive_texture, texture_formats,
};
use super::settings::TaaSettings;
use super::uniforms::TaaParams;

/// Embedded TAA shader source.
pub const TAA_SHADER: &str = include_str!("../shaders/taa.wgsl");

/// TAA render pipeline.
///
/// This pipeline implements temporal anti-aliasing using history accumulation
/// with motion vector reprojection and neighborhood clamping.
///
/// # AAA-Style Features
///
/// The pipeline supports full AAA-grade TAA when all optional textures are provided:
/// - **Linear depth** (`R32Float`) - For depth-based disocclusion detection
/// - **Normals** (`Rgba16Float`) - For normal-based disocclusion detection
/// - **Moments** (`Rg16Float`) - For temporal variance tracking (E[Y], E[Y^2])
/// - **Reactive mask** (`R8Unorm`) - For particles/transparents (bypass TAA)
///
/// # Basic Bind Group Layout
///
/// - Group 0, Binding 0: Current frame texture (`texture_2d`<f32>)
/// - Group 0, Binding 1: History frame texture (`texture_2d`<f32>)
/// - Group 0, Binding 2: Motion vectors texture (`texture_2d`<f32>)
/// - Group 0, Binding 3: Linear sampler
/// - Group 0, Binding 4: TAA params uniform buffer
///
/// # Extended Bind Group Layout (AAA mode)
///
/// - Group 0, Binding 5: Current depth linear (`texture_2d`<f32>)
/// - Group 0, Binding 6: History depth linear (`texture_2d`<f32>)
/// - Group 0, Binding 7: Current normals (`texture_2d`<f32>)
/// - Group 0, Binding 8: History normals (`texture_2d`<f32>)
/// - Group 0, Binding 9: History moments (`texture_2d`<f32>)
/// - Group 0, Binding 10: Current reactive mask (`texture_2d`<f32>)
/// - Group 0, Binding 11: Point sampler
///
/// # Usage
///
/// ```ignore
/// // Create pipeline once at initialization
/// let taa = TaaPipeline::new(&device, &queue, width, height, &TaaSettings::default());
///
/// // Each frame:
/// // 1. Get jitter and apply to projection matrix
/// let jitter = taa.get_current_jitter();
///
/// // 2. Render scene (current frame goes to taa.current_view())
///
/// // 3. Apply TAA resolve (depth and normal are optional for AAA-style disocclusion)
/// taa.render(&device, &mut encoder, &queue, &current_frame, None, None, Some(&motion_vectors));
///
/// // 4. Use taa.output_view() as input to next post-process stage
/// ```
pub struct TaaPipeline {
    // =========================================================================
    // Compute Pipeline
    // =========================================================================
    /// Compute pipeline for AAA-style TAA resolve.
    pub pipeline: wgpu::ComputePipeline,
    /// Bind group layout for inputs (group 0): textures + samplers.
    pub input_layout: BindGroupLayout,
    /// Bind group layout for outputs (group 1): storage textures.
    pub output_layout: BindGroupLayout,
    /// Bind group layout for uniforms (group 2): params buffer.
    pub params_layout: BindGroupLayout,

    // =========================================================================
    // Core textures
    // =========================================================================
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

    // =========================================================================
    // AAA-style textures
    // =========================================================================
    /// Linear depth textures (ping-pong for disocclusion detection).
    /// Format: `R32Float`
    depth_textures: [Texture; 2],
    /// Linear depth texture views.
    depth_views: [TextureView; 2],

    /// Normal textures (ping-pong for disocclusion detection).
    /// Format: `Rgba16Float`, stores xyz in [-1,1]
    normal_textures: [Texture; 2],
    /// Normal texture views.
    normal_views: [TextureView; 2],

    /// Moments textures (ping-pong for temporal variance).
    /// Format: `Rg16Float`, stores (E[Y], E[Y^2])
    moments_textures: [Texture; 2],
    /// Moments texture views.
    moments_views: [TextureView; 2],

    /// Reactive mask texture (for particles/transparents).
    /// Format: `R8Unorm`, 0=normal TAA, 1=bypass TAA
    reactive_texture: Texture,
    /// Reactive mask texture view.
    reactive_view: TextureView,

    // =========================================================================
    // Samplers
    // =========================================================================
    /// Linear sampler for color history (bilinear interpolation).
    pub sampler: Sampler,
    /// Point sampler for motion/depth/normal (nearest, no edge bleed).
    pub point_sampler: Sampler,

    // =========================================================================
    // State
    // =========================================================================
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
    /// Creates a new TAA compute pipeline.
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
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        settings: &TaaSettings,
    ) -> Self {
        // =====================================================================
        // Input Bind Group Layout (Group 0)
        // =====================================================================
        let input_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("TAA Input Bind Group Layout"),
            entries: &[
                // binding 0: curr_color_hdr
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 1: curr_depth_lin
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 2: curr_normal
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 3: curr_motion
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 4: curr_reactive
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 5: hist_color_hdr
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 6: hist_depth_lin
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 7: hist_normal
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 8: hist_moments
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 9: samp_linear
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // binding 10: samp_point
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
            ],
        });

        // =====================================================================
        // Output Bind Group Layout (Group 1)
        // =====================================================================
        let output_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("TAA Output Bind Group Layout"),
            entries: &[
                // binding 0: out_color_hdr (storage texture)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: texture_formats::COLOR_HDR,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                // binding 1: out_moments (storage texture)
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: texture_formats::MOMENTS,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });

        // =====================================================================
        // Params Bind Group Layout (Group 2)
        // =====================================================================
        let params_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("TAA Params Bind Group Layout"),
            entries: &[
                // binding 0: params uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // =====================================================================
        // Compute Pipeline
        // =====================================================================
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("TAA Pipeline Layout"),
            bind_group_layouts: &[&input_layout, &output_layout, &params_layout],
            immediate_size: 0,
        });

        let shader_module = shader::create_shader_module(device, TAA_SHADER, "TAA Compute Shader");

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("TAA Compute Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader_module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        // =====================================================================
        // Samplers
        // =====================================================================
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("TAA Linear Sampler"),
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
            create_history_texture(device, width, height, 0),
            create_history_texture(device, width, height, 1),
        ];
        let history_views = [
            history_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            history_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Create motion vectors texture and initialize to zero
        // (zero motion = sample history at same UV, correct for static scenes)
        let motion_texture = create_motion_texture(device, width, height);
        clear_motion_texture(queue, &motion_texture, width, height);
        let motion_view = motion_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // =====================================================================
        // AAA-Style Textures
        // =====================================================================

        // Create linear depth textures (ping-pong for disocclusion detection)
        let depth_textures = [
            create_depth_texture(device, width, height, 0),
            create_depth_texture(device, width, height, 1),
        ];
        clear_texture_r32(queue, &depth_textures[0], width, height);
        clear_texture_r32(queue, &depth_textures[1], width, height);
        let depth_views = [
            depth_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            depth_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Create normal textures (ping-pong for disocclusion detection)
        let normal_textures = [
            create_normal_texture(device, width, height, 0),
            create_normal_texture(device, width, height, 1),
        ];
        clear_texture_rgba16(queue, &normal_textures[0], width, height);
        clear_texture_rgba16(queue, &normal_textures[1], width, height);
        let normal_views = [
            normal_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            normal_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Create moments textures (Rgba16Float for storage compatibility)
        let moments_textures = [
            create_moments_texture(device, width, height, 0),
            create_moments_texture(device, width, height, 1),
        ];
        clear_texture_rgba16(queue, &moments_textures[0], width, height);
        clear_texture_rgba16(queue, &moments_textures[1], width, height);
        let moments_views = [
            moments_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            moments_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Create reactive mask texture (for particles/transparents)
        let reactive_texture = create_reactive_texture(device, width, height);
        clear_texture_r8(queue, &reactive_texture, width, height);
        let reactive_view = reactive_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create point sampler for motion/depth/normal (prevents edge bleeding)
        let point_sampler = create_point_sampler(device);

        // Pre-compute jitter sequence
        let jitter_sequence: Vec<[f32; 2]> = (0..settings.jitter_samples)
            .map(|i| get_jitter_offset(i, settings.jitter_samples))
            .collect();

        Self {
            pipeline,
            input_layout,
            output_layout,
            params_layout,
            // Core textures
            history_textures,
            history_views,
            current_history: 0,
            motion_texture,
            motion_view,
            // AAA-style textures
            depth_textures,
            depth_views,
            normal_textures,
            normal_views,
            moments_textures,
            moments_views,
            reactive_texture,
            reactive_view,
            // Samplers
            sampler,
            point_sampler,
            // State
            params_buffer,
            settings: *settings,
            jitter_index: 0,
            jitter_sequence,
            width,
            height,
        }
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
            create_history_texture(device, width, height, 0),
            create_history_texture(device, width, height, 1),
        ];
        self.history_views = [
            self.history_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.history_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Recreate motion texture and initialize to zero
        self.motion_texture = create_motion_texture(device, width, height);
        clear_motion_texture(queue, &self.motion_texture, width, height);
        self.motion_view = self
            .motion_texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // =====================================================================
        // Recreate AAA-style textures
        // =====================================================================

        // Recreate linear depth textures
        self.depth_textures = [
            create_depth_texture(device, width, height, 0),
            create_depth_texture(device, width, height, 1),
        ];
        clear_texture_r32(queue, &self.depth_textures[0], width, height);
        clear_texture_r32(queue, &self.depth_textures[1], width, height);
        self.depth_views = [
            self.depth_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.depth_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Recreate normal textures
        self.normal_textures = [
            create_normal_texture(device, width, height, 0),
            create_normal_texture(device, width, height, 1),
        ];
        clear_texture_rgba16(queue, &self.normal_textures[0], width, height);
        clear_texture_rgba16(queue, &self.normal_textures[1], width, height);
        self.normal_views = [
            self.normal_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.normal_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Recreate moments textures (Rgba16Float for storage compatibility)
        self.moments_textures = [
            create_moments_texture(device, width, height, 0),
            create_moments_texture(device, width, height, 1),
        ];
        clear_texture_rgba16(queue, &self.moments_textures[0], width, height);
        clear_texture_rgba16(queue, &self.moments_textures[1], width, height);
        self.moments_views = [
            self.moments_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.moments_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Recreate reactive mask texture
        self.reactive_texture = create_reactive_texture(device, width, height);
        clear_texture_r8(queue, &self.reactive_texture, width, height);
        self.reactive_view = self
            .reactive_texture
            .create_view(&wgpu::TextureViewDescriptor::default());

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

    // =========================================================================
    // AAA-Style Texture Accessors
    // =========================================================================

    /// Returns the current linear depth texture view (for writing by PBR shader).
    ///
    /// The PBR shader should write linear depth to this texture for AAA-style TAA.
    #[must_use]
    pub fn depth_write_view(&self) -> &TextureView {
        // Current frame writes to the "write" buffer (opposite of read)
        &self.depth_views[(self.current_history + 1) % 2]
    }

    /// Returns the history linear depth texture view (for reading during resolve).
    #[must_use]
    pub fn depth_read_view(&self) -> &TextureView {
        &self.depth_views[self.current_history]
    }

    /// Returns the current normal texture view (for writing by PBR shader).
    ///
    /// The PBR shader should write view-space normals to this texture for AAA-style TAA.
    #[must_use]
    pub fn normal_write_view(&self) -> &TextureView {
        &self.normal_views[(self.current_history + 1) % 2]
    }

    /// Returns the history normal texture view (for reading during resolve).
    #[must_use]
    pub fn normal_read_view(&self) -> &TextureView {
        &self.normal_views[self.current_history]
    }

    /// Returns the current moments texture view (for writing during resolve).
    ///
    /// The TAA resolve writes updated moments (E[Y], E[Y^2]) to this texture.
    #[must_use]
    pub fn moments_write_view(&self) -> &TextureView {
        &self.moments_views[(self.current_history + 1) % 2]
    }

    /// Returns the history moments texture view (for reading during resolve).
    #[must_use]
    pub fn moments_read_view(&self) -> &TextureView {
        &self.moments_views[self.current_history]
    }

    /// Returns the reactive mask texture view.
    ///
    /// Particles, transparents, and other effects that should bypass TAA
    /// can write their mask value here (0=normal TAA, 1=bypass TAA).
    #[must_use]
    pub fn reactive_view(&self) -> &TextureView {
        &self.reactive_view
    }

    /// Returns the point sampler (for motion/depth/normal sampling).
    ///
    /// Use this sampler when sampling motion vectors, depth, or normals
    /// to prevent edge bleeding artifacts.
    #[must_use]
    pub fn point_sampler(&self) -> &Sampler {
        &self.point_sampler
    }

    /// Returns the linear sampler (for color history sampling).
    #[must_use]
    pub fn linear_sampler(&self) -> &Sampler {
        &self.sampler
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

    /// Creates bind groups for TAA compute shader.
    ///
    /// Returns (`input_bind_group`, `output_bind_group`, `params_bind_group`).
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `current_frame` - The current frame's HDR texture view
    /// * `current_depth` - The current frame's linear depth view (optional, uses internal)
    /// * `current_normal` - The current frame's normal view (optional, uses internal)
    /// * `motion_view` - The motion vectors texture view (optional, uses internal)
    ///
    /// # Returns
    ///
    /// A tuple of (input, output, params) bind groups for compute dispatch.
    #[must_use]
    pub fn create_bind_groups(
        &self,
        device: &Device,
        current_frame: &TextureView,
        current_depth: Option<&TextureView>,
        current_normal: Option<&TextureView>,
        motion_view: Option<&TextureView>,
    ) -> (BindGroup, BindGroup, BindGroup) {
        // Input bind group (group 0): all input textures + samplers
        let input_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("TAA Input Bind Group"),
            layout: &self.input_layout,
            entries: &[
                // binding 0: curr_color_hdr
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(current_frame),
                },
                // binding 1: curr_depth_lin
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        current_depth.unwrap_or(self.depth_write_view()),
                    ),
                },
                // binding 2: curr_normal
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        current_normal.unwrap_or(self.normal_write_view()),
                    ),
                },
                // binding 3: curr_motion
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        motion_view.unwrap_or(&self.motion_view),
                    ),
                },
                // binding 4: curr_reactive
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&self.reactive_view),
                },
                // binding 5: hist_color_hdr
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(self.history_read_view()),
                },
                // binding 6: hist_depth_lin
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(self.depth_read_view()),
                },
                // binding 7: hist_normal
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(self.normal_read_view()),
                },
                // binding 8: hist_moments
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(self.moments_read_view()),
                },
                // binding 9: samp_linear
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                // binding 10: samp_point
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::Sampler(&self.point_sampler),
                },
            ],
        });

        // Output bind group (group 1): storage textures for compute output
        let output_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("TAA Output Bind Group"),
            layout: &self.output_layout,
            entries: &[
                // binding 0: out_color_hdr
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(self.history_write_view()),
                },
                // binding 1: out_moments
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(self.moments_write_view()),
                },
            ],
        });

        // Params bind group (group 2): uniform buffer
        let params_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("TAA Params Bind Group"),
            layout: &self.params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.params_buffer.as_entire_binding(),
            }],
        });

        (input_bind_group, output_bind_group, params_bind_group)
    }

    /// Renders TAA resolve pass using compute shader.
    ///
    /// Takes the current HDR frame and motion vectors, blends with history,
    /// and produces a temporally anti-aliased result.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `encoder` - Command encoder for recording compute passes
    /// * `queue` - The WebGPU queue for buffer updates
    /// * `current_frame` - The current frame's HDR texture view
    /// * `current_depth` - The current frame's linear depth view (optional)
    /// * `current_normal` - The current frame's normal view (optional)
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
        current_depth: Option<&TextureView>,
        current_normal: Option<&TextureView>,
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

        // Create bind groups for compute shader
        let (input_bind_group, output_bind_group, params_bind_group) = self.create_bind_groups(
            device,
            current_frame,
            current_depth,
            current_normal,
            motion_view,
        );

        // Calculate workgroup count (8x8 workgroups)
        let workgroup_x = self.width.div_ceil(8);
        let workgroup_y = self.height.div_ceil(8);

        // Begin compute pass
        {
            let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("TAA Resolve Compute Pass"),
                timestamp_writes: None,
            });

            compute_pass.set_pipeline(&self.pipeline);
            compute_pass.set_bind_group(0, &input_bind_group, &[]);
            compute_pass.set_bind_group(1, &output_bind_group, &[]);
            compute_pass.set_bind_group(2, &params_bind_group, &[]);
            compute_pass.dispatch_workgroups(workgroup_x, workgroup_y, 1);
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
