//! TAA render pipeline.
//!
//! This module contains the main TAA pipeline implementation for temporal anti-aliasing.

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, Device, Queue, Sampler, Texture, TextureView,
};

use crate::shader;

use super::bind_groups::{
    create_input_bind_group, create_input_layout, create_output_bind_group, create_output_layout,
    create_params_bind_group, create_params_layout, TaaInputViews, TaaOutputViews,
};
use super::jitter::get_jitter_offset;
use super::resources::{
    clear_motion_texture, clear_texture_r32, clear_texture_r8, clear_texture_rgba16,
    create_depth_texture, create_history_texture, create_linear_sampler, create_moments_texture,
    create_motion_texture, create_normal_texture, create_point_sampler, create_reactive_texture,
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
/// See module documentation for detailed usage information.
pub struct TaaPipeline {
    /// Compute pipeline for AAA-style TAA resolve.
    pub pipeline: wgpu::ComputePipeline,
    /// Bind group layout for inputs (group 0): textures + samplers.
    pub input_layout: BindGroupLayout,
    /// Bind group layout for outputs (group 1): storage textures.
    pub output_layout: BindGroupLayout,
    /// Bind group layout for uniforms (group 2): params buffer.
    pub params_layout: BindGroupLayout,

    // Core textures
    history_textures: [Texture; 2],
    history_views: [TextureView; 2],
    current_history: usize,
    motion_texture: Texture,
    motion_view: TextureView,

    // AAA-style textures
    depth_textures: [Texture; 2],
    depth_views: [TextureView; 2],
    normal_textures: [Texture; 2],
    normal_views: [TextureView; 2],
    moments_textures: [Texture; 2],
    moments_views: [TextureView; 2],
    reactive_texture: Texture,
    reactive_view: TextureView,

    // Samplers
    /// Linear sampler for color history (bilinear interpolation).
    pub sampler: Sampler,
    /// Point sampler for motion/depth/normal (nearest, no edge bleed).
    pub point_sampler: Sampler,

    // State
    /// Uniform buffer for TAA parameters.
    pub params_buffer: Buffer,
    /// Current TAA settings.
    pub settings: TaaSettings,
    jitter_index: u32,
    jitter_sequence: Vec<[f32; 2]>,
    width: u32,
    height: u32,
}

impl TaaPipeline {
    /// Creates a new TAA compute pipeline.
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        settings: &TaaSettings,
    ) -> Self {
        let input_layout = create_input_layout(device);
        let output_layout = create_output_layout(device);
        let params_layout = create_params_layout(device);

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("TAA Pipeline Layout"),
            bind_group_layouts: &[
                Some(&input_layout),
                Some(&output_layout),
                Some(&params_layout),
            ],
            immediate_size: 0,
        });

        let shader_module = shader::create_shader_module(device, TAA_SHADER, "TAA Compute Shader");

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("TAA Compute Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader_module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });

        let sampler = create_linear_sampler(device);
        let point_sampler = create_point_sampler(device);

        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("TAA Params Buffer"),
            size: std::mem::size_of::<TaaParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let history_textures = [
            create_history_texture(device, width, height, 0),
            create_history_texture(device, width, height, 1),
        ];
        let history_views = [
            history_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            history_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        let motion_texture = create_motion_texture(device, width, height);
        clear_motion_texture(queue, &motion_texture, width, height);
        let motion_view = motion_texture.create_view(&wgpu::TextureViewDescriptor::default());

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

        let reactive_texture = create_reactive_texture(device, width, height);
        clear_texture_r8(queue, &reactive_texture, width, height);
        let reactive_view = reactive_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let jitter_sequence: Vec<[f32; 2]> = (0..settings.jitter_samples)
            .map(|i| get_jitter_offset(i, settings.jitter_samples))
            .collect();

        Self {
            pipeline,
            input_layout,
            output_layout,
            params_layout,
            history_textures,
            history_views,
            current_history: 0,
            motion_texture,
            motion_view,
            depth_textures,
            depth_views,
            normal_textures,
            normal_views,
            moments_textures,
            moments_views,
            reactive_texture,
            reactive_view,
            sampler,
            point_sampler,
            params_buffer,
            settings: *settings,
            jitter_index: 0,
            jitter_sequence,
            width,
            height,
        }
    }

    /// Resizes the TAA pipeline for a new render target size.
    pub fn resize(&mut self, device: &Device, queue: &Queue, width: u32, height: u32) {
        if width == 0 || height == 0 || (self.width == width && self.height == height) {
            return;
        }

        self.width = width;
        self.height = height;

        self.history_textures = [
            create_history_texture(device, width, height, 0),
            create_history_texture(device, width, height, 1),
        ];
        self.history_views = [
            self.history_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.history_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        self.motion_texture = create_motion_texture(device, width, height);
        clear_motion_texture(queue, &self.motion_texture, width, height);
        self.motion_view = self
            .motion_texture
            .create_view(&wgpu::TextureViewDescriptor::default());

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

        self.reactive_texture = create_reactive_texture(device, width, height);
        clear_texture_r8(queue, &self.reactive_texture, width, height);
        self.reactive_view = self
            .reactive_texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        self.current_history = 0;
        self.jitter_index = 0;
    }

    /// Returns the current jitter offset for camera projection.
    #[must_use]
    pub fn get_current_jitter(&self) -> [f32; 2] {
        if self.settings.enabled {
            self.jitter_sequence[self.jitter_index as usize % self.jitter_sequence.len()]
        } else {
            [0.0, 0.0]
        }
    }

    /// Returns the motion vectors texture view.
    #[must_use]
    pub fn motion_view(&self) -> &TextureView {
        &self.motion_view
    }

    /// Returns the output (resolved) texture view.
    #[must_use]
    pub fn output_view(&self) -> &TextureView {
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

    /// Returns the current linear depth texture view (for writing by PBR shader).
    #[must_use]
    pub fn depth_write_view(&self) -> &TextureView {
        &self.depth_views[(self.current_history + 1) % 2]
    }

    /// Returns the history linear depth texture view (for reading during resolve).
    #[must_use]
    pub fn depth_read_view(&self) -> &TextureView {
        &self.depth_views[self.current_history]
    }

    /// Returns the current normal texture view (for writing by PBR shader).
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
    #[must_use]
    pub fn reactive_view(&self) -> &TextureView {
        &self.reactive_view
    }

    /// Returns the point sampler (for motion/depth/normal sampling).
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
        if settings.jitter_samples != self.settings.jitter_samples {
            self.jitter_sequence = (0..settings.jitter_samples)
                .map(|i| get_jitter_offset(i, settings.jitter_samples))
                .collect();
        }
        self.settings = settings;
    }

    /// Creates bind groups for TAA compute shader.
    #[must_use]
    pub fn create_bind_groups(
        &self,
        device: &Device,
        current_frame: &TextureView,
        current_depth: Option<&TextureView>,
        current_normal: Option<&TextureView>,
        motion_view: Option<&TextureView>,
    ) -> (BindGroup, BindGroup, BindGroup) {
        let input_views = TaaInputViews {
            current_color: current_frame,
            current_depth: current_depth.unwrap_or(self.depth_write_view()),
            current_normal: current_normal.unwrap_or(self.normal_write_view()),
            current_motion: motion_view.unwrap_or(&self.motion_view),
            current_reactive: &self.reactive_view,
            history_color: self.history_read_view(),
            history_depth: self.depth_read_view(),
            history_normal: self.normal_read_view(),
            history_moments: self.moments_read_view(),
            linear_sampler: &self.sampler,
            point_sampler: &self.point_sampler,
        };

        let output_views = TaaOutputViews {
            output_color: self.history_write_view(),
            output_moments: self.moments_write_view(),
            output_depth: self.depth_write_view(),
        };

        let input_bind_group = create_input_bind_group(device, &self.input_layout, &input_views);
        let output_bind_group =
            create_output_bind_group(device, &self.output_layout, &output_views);
        let params_bind_group =
            create_params_bind_group(device, &self.params_layout, &self.params_buffer);

        (input_bind_group, output_bind_group, params_bind_group)
    }

    /// Renders TAA resolve pass using compute shader.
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
            return &self.history_views[0];
        }

        let params = TaaParams::new(&self.settings, self.width, self.height);
        queue.write_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));

        let (input_bind_group, output_bind_group, params_bind_group) = self.create_bind_groups(
            device,
            current_frame,
            current_depth,
            current_normal,
            motion_view,
        );

        let workgroup_x = self.width.div_ceil(8);
        let workgroup_y = self.height.div_ceil(8);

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

        self.current_history = (self.current_history + 1) % 2;
        self.jitter_index = (self.jitter_index + 1) % self.settings.jitter_samples;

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
