//! Screen-Space Ambient Occlusion (SSAO) implementation.
//!
//! This module provides SSAO rendering capabilities for adding depth and realism
//! to 3D scenes by approximating ambient occlusion in screen space.
//!
//! # Algorithm
//!
//! SSAO works by:
//! 1. For each pixel, reconstruct its view-space position from the depth buffer
//! 2. Sample a hemisphere of points around the position, oriented by the surface normal
//! 3. For each sample, check if it's occluded by nearby geometry
//! 4. Accumulate occlusion factors and apply bilateral blur to reduce noise
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{SsaoPipeline, SsaoSettings};
//!
//! // Create SSAO pipeline with default settings
//! let settings = SsaoSettings::default();
//! let ssao = SsaoPipeline::new(&device, &queue, width, height, &settings);
//!
//! // Generate SSAO texture
//! let ao_texture = ssao.render(&mut encoder, &depth_view, &normal_view, &camera_uniform);
//! ```
//!
//! # References
//!
//! - [John Chapman's SSAO Tutorial](http://john-chapman-graphics.blogspot.com/2013/01/ssao-tutorial.html)
//! - [Learn OpenGL: SSAO](https://learnopengl.com/Advanced-Lighting/SSAO)

use serde::{Deserialize, Serialize};
use wgpu::util::DeviceExt;
use wgpu::{
    BindGroupLayout, Buffer, CommandEncoder, Device, Queue, RenderPipeline, Sampler, Texture,
    TextureView,
};

/// Default number of samples per pixel for SSAO.
pub const DEFAULT_SSAO_SAMPLE_COUNT: u32 = 32;

/// Default SSAO radius.
pub const DEFAULT_SSAO_RADIUS: f32 = 0.5;

/// Default SSAO bias.
pub const DEFAULT_SSAO_BIAS: f32 = 0.025;

/// Default SSAO intensity.
pub const DEFAULT_SSAO_INTENSITY: f32 = 1.0;

/// Default blur radius (number of blur passes).
pub const DEFAULT_BLUR_RADIUS: u32 = 2;

/// Size of the noise texture (4x4).
pub const NOISE_TEXTURE_SIZE: u32 = 4;

/// Maximum number of samples supported in the shader.
pub const MAX_SSAO_SAMPLES: usize = 64;

/// SSAO configuration settings.
///
/// Controls the quality and appearance of the ambient occlusion effect.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SsaoSettings {
    /// Sample radius in world units. Larger values detect occlusion at greater distances.
    /// Default: 0.5
    pub radius: f32,

    /// Depth bias to prevent self-occlusion artifacts.
    /// Default: 0.025
    pub bias: f32,

    /// Intensity/strength of the ambient occlusion effect.
    /// Values > 1.0 increase darkness, < 1.0 reduce it.
    /// Default: 1.0
    pub intensity: f32,

    /// Number of samples per pixel (16-64).
    /// Higher values produce smoother results but are more expensive.
    /// Default: 32
    pub sample_count: u32,

    /// Number of blur passes to apply.
    /// More passes produce smoother results.
    /// Default: 2
    pub blur_radius: u32,

    /// Whether SSAO is enabled.
    /// Default: true
    pub enabled: bool,
}

impl Default for SsaoSettings {
    fn default() -> Self {
        Self {
            radius: DEFAULT_SSAO_RADIUS,
            bias: DEFAULT_SSAO_BIAS,
            intensity: DEFAULT_SSAO_INTENSITY,
            sample_count: DEFAULT_SSAO_SAMPLE_COUNT,
            blur_radius: DEFAULT_BLUR_RADIUS,
            enabled: true,
        }
    }
}

impl SsaoSettings {
    /// Creates settings for high quality SSAO (more samples, larger radius).
    #[must_use]
    pub fn high_quality() -> Self {
        Self {
            radius: 0.75,
            bias: 0.02,
            intensity: 1.2,
            sample_count: 64,
            blur_radius: 3,
            enabled: true,
        }
    }

    /// Creates settings for low quality SSAO (fewer samples, smaller radius).
    /// Suitable for lower-end hardware.
    #[must_use]
    pub fn low_quality() -> Self {
        Self {
            radius: 0.3,
            bias: 0.03,
            intensity: 0.8,
            sample_count: 16,
            blur_radius: 1,
            enabled: true,
        }
    }

    /// Creates settings for medium quality SSAO.
    #[must_use]
    pub fn medium_quality() -> Self {
        Self::default()
    }
}

/// SSAO uniform data for GPU.
///
/// This structure is passed to the SSAO shader and contains all necessary
/// parameters for the SSAO calculation.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SsaoParams {
    /// Sample kernel (xyz = direction, w = unused).
    /// 64 samples maximum.
    pub samples: [[f32; 4]; MAX_SSAO_SAMPLES],

    /// Number of samples to use (clamped to `MAX_SSAO_SAMPLES`).
    pub sample_count: u32,

    /// Sample radius in view space.
    pub radius: f32,

    /// Depth bias to prevent self-occlusion.
    pub bias: f32,

    /// AO intensity multiplier.
    pub intensity: f32,

    /// Scale factor for noise texture (`screen_size` / `noise_size`).
    pub noise_scale: [f32; 2],

    /// Padding for alignment.
    pub _padding: [f32; 2],
}

impl Default for SsaoParams {
    fn default() -> Self {
        Self {
            samples: [[0.0; 4]; MAX_SSAO_SAMPLES],
            sample_count: DEFAULT_SSAO_SAMPLE_COUNT,
            radius: DEFAULT_SSAO_RADIUS,
            bias: DEFAULT_SSAO_BIAS,
            intensity: DEFAULT_SSAO_INTENSITY,
            noise_scale: [1.0, 1.0],
            _padding: [0.0; 2],
        }
    }
}

/// Camera uniform for SSAO.
///
/// Contains the projection and inverse projection matrices needed
/// to reconstruct view-space positions from depth.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SsaoCameraUniform {
    /// Projection matrix.
    pub proj: [[f32; 4]; 4],

    /// Inverse projection matrix for position reconstruction.
    pub inverse_proj: [[f32; 4]; 4],

    /// Near plane distance.
    pub near: f32,

    /// Far plane distance.
    pub far: f32,

    /// Padding for alignment.
    pub _padding: [f32; 2],
}

impl Default for SsaoCameraUniform {
    fn default() -> Self {
        Self {
            proj: [[0.0; 4]; 4],
            inverse_proj: [[0.0; 4]; 4],
            near: 0.1,
            far: 1000.0,
            _padding: [0.0; 2],
        }
    }
}

/// SSAO rendering pipeline.
///
/// Manages the GPU resources and pipelines needed to render SSAO.
/// This includes the SSAO generation pass and optional blur passes.
pub struct SsaoPipeline {
    /// SSAO generation render pipeline.
    ssao_pipeline: RenderPipeline,

    /// Blur render pipeline (bilateral blur).
    blur_pipeline: RenderPipeline,

    /// Bind group layout for SSAO pass.
    ssao_bind_group_layout: BindGroupLayout,

    /// Bind group layout for blur pass.
    blur_bind_group_layout: BindGroupLayout,

    /// SSAO output texture.
    ssao_texture: Texture,

    /// SSAO output texture view.
    ssao_texture_view: TextureView,

    /// Intermediate blur texture.
    blur_texture: Texture,

    /// Intermediate blur texture view.
    blur_texture_view: TextureView,

    /// 4x4 noise texture for random rotations.
    #[allow(dead_code)]
    noise_texture: Texture,

    /// Noise texture view.
    noise_texture_view: TextureView,

    /// Point sampler for depth/normal textures.
    point_sampler: Sampler,

    /// Repeat sampler for noise texture.
    repeat_sampler: Sampler,

    /// Uniform buffer for SSAO parameters.
    ssao_params_buffer: Buffer,

    /// Uniform buffer for camera data.
    camera_buffer: Buffer,

    /// Current settings.
    settings: SsaoSettings,

    /// Current width of the SSAO texture.
    width: u32,

    /// Current height of the SSAO texture.
    height: u32,
}

impl SsaoPipeline {
    /// Creates a new SSAO pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue for uploading data
    /// * `width` - Width of the render target
    /// * `height` - Height of the render target
    /// * `settings` - SSAO configuration settings
    ///
    /// # Returns
    ///
    /// A new `SsaoPipeline` instance.
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        settings: &SsaoSettings,
    ) -> Self {
        // Generate sample kernel
        let samples = generate_hemisphere_samples(settings.sample_count);

        // Create noise texture
        let (noise_texture, noise_texture_view) = create_noise_texture(device, queue);

        // Create SSAO output texture
        let (ssao_texture, ssao_texture_view) = create_ssao_texture(device, width, height);

        // Create blur intermediate texture
        let (blur_texture, blur_texture_view) = create_ssao_texture(device, width, height);

        // Create samplers
        let point_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSAO Point Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let repeat_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSAO Repeat Sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        // Create SSAO params uniform buffer
        let mut ssao_params = SsaoParams::default();
        ssao_params.sample_count = settings.sample_count.min(MAX_SSAO_SAMPLES as u32);
        ssao_params.radius = settings.radius;
        ssao_params.bias = settings.bias;
        ssao_params.intensity = settings.intensity;
        ssao_params.noise_scale = [
            width as f32 / NOISE_TEXTURE_SIZE as f32,
            height as f32 / NOISE_TEXTURE_SIZE as f32,
        ];

        // Copy samples into params
        for (i, sample) in samples.iter().enumerate().take(MAX_SSAO_SAMPLES) {
            ssao_params.samples[i] = *sample;
        }

        let ssao_params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("SSAO Params Buffer"),
            contents: bytemuck::bytes_of(&ssao_params),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Create camera uniform buffer
        let camera_uniform = SsaoCameraUniform::default();
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("SSAO Camera Buffer"),
            contents: bytemuck::bytes_of(&camera_uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Create bind group layouts
        let ssao_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("SSAO Bind Group Layout"),
                entries: &[
                    // Depth texture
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
                    // Normal texture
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
                    // Noise texture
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
                    // Point sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                        count: None,
                    },
                    // Repeat sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                        count: None,
                    },
                    // SSAO params uniform
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    // Camera uniform
                    wgpu::BindGroupLayoutEntry {
                        binding: 6,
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

        let blur_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("SSAO Blur Bind Group Layout"),
                entries: &[
                    // Input AO texture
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
                    // Depth texture (for edge-aware blur)
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // Sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                        count: None,
                    },
                    // Blur direction uniform (x for horizontal, y for vertical)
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

        // Create SSAO shader module
        let ssao_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("SSAO Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/ssao.wgsl").into()),
        });

        // Create blur shader module
        let blur_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("SSAO Blur Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/ssao_blur.wgsl").into()),
        });

        // Create SSAO pipeline layout
        let ssao_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SSAO Pipeline Layout"),
            bind_group_layouts: &[Some(&ssao_bind_group_layout)],
            immediate_size: 0,
        });

        // Create blur pipeline layout
        let blur_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SSAO Blur Pipeline Layout"),
            bind_group_layouts: &[Some(&blur_bind_group_layout)],
            immediate_size: 0,
        });

        // Create SSAO render pipeline
        let ssao_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("SSAO Pipeline"),
            layout: Some(&ssao_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &ssao_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &ssao_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::R8Unorm,
                    blend: None,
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

        // Create blur render pipeline
        let blur_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("SSAO Blur Pipeline"),
            layout: Some(&blur_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &blur_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &blur_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::R8Unorm,
                    blend: None,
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

        Self {
            ssao_pipeline,
            blur_pipeline,
            ssao_bind_group_layout,
            blur_bind_group_layout,
            ssao_texture,
            ssao_texture_view,
            blur_texture,
            blur_texture_view,
            noise_texture,
            noise_texture_view,
            point_sampler,
            repeat_sampler,
            ssao_params_buffer,
            camera_buffer,
            settings: settings.clone(),
            width,
            height,
        }
    }

    /// Resizes the SSAO textures to match the new dimensions.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `width` - New width
    /// * `height` - New height
    pub fn resize(&mut self, device: &Device, queue: &Queue, width: u32, height: u32) {
        if width == self.width && height == self.height {
            return;
        }

        self.width = width;
        self.height = height;

        // Recreate SSAO texture
        let (ssao_texture, ssao_texture_view) = create_ssao_texture(device, width, height);
        self.ssao_texture = ssao_texture;
        self.ssao_texture_view = ssao_texture_view;

        // Recreate blur texture
        let (blur_texture, blur_texture_view) = create_ssao_texture(device, width, height);
        self.blur_texture = blur_texture;
        self.blur_texture_view = blur_texture_view;

        // Update noise scale in params
        let noise_scale = [
            width as f32 / NOISE_TEXTURE_SIZE as f32,
            height as f32 / NOISE_TEXTURE_SIZE as f32,
        ];

        // We need to update the buffer - create new params and write
        let mut params = SsaoParams::default();
        let samples = generate_hemisphere_samples(self.settings.sample_count);
        params.sample_count = self.settings.sample_count.min(MAX_SSAO_SAMPLES as u32);
        params.radius = self.settings.radius;
        params.bias = self.settings.bias;
        params.intensity = self.settings.intensity;
        params.noise_scale = noise_scale;

        for (i, sample) in samples.iter().enumerate().take(MAX_SSAO_SAMPLES) {
            params.samples[i] = *sample;
        }

        queue.write_buffer(&self.ssao_params_buffer, 0, bytemuck::bytes_of(&params));
    }

    /// Updates the SSAO settings.
    ///
    /// # Arguments
    ///
    /// * `queue` - The WebGPU queue
    /// * `settings` - New settings to apply
    pub fn update_settings(&mut self, queue: &Queue, settings: &SsaoSettings) {
        self.settings = settings.clone();

        let samples = generate_hemisphere_samples(settings.sample_count);

        let mut params = SsaoParams::default();
        params.sample_count = settings.sample_count.min(MAX_SSAO_SAMPLES as u32);
        params.radius = settings.radius;
        params.bias = settings.bias;
        params.intensity = settings.intensity;
        params.noise_scale = [
            self.width as f32 / NOISE_TEXTURE_SIZE as f32,
            self.height as f32 / NOISE_TEXTURE_SIZE as f32,
        ];

        for (i, sample) in samples.iter().enumerate().take(MAX_SSAO_SAMPLES) {
            params.samples[i] = *sample;
        }

        queue.write_buffer(&self.ssao_params_buffer, 0, bytemuck::bytes_of(&params));
    }

    /// Updates the camera uniform for SSAO.
    ///
    /// # Arguments
    ///
    /// * `queue` - The WebGPU queue
    /// * `camera` - Camera uniform data
    pub fn update_camera(&self, queue: &Queue, camera: &SsaoCameraUniform) {
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(camera));
    }

    /// Renders SSAO and returns a reference to the AO texture view.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `encoder` - Command encoder for recording render commands
    /// * `depth_view` - View of the depth texture
    /// * `normal_view` - View of the world-space normal texture
    ///
    /// # Returns
    ///
    /// Reference to the SSAO texture view that can be used in compositing.
    pub fn render(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        depth_view: &TextureView,
        normal_view: &TextureView,
    ) -> &TextureView {
        if !self.settings.enabled {
            return &self.ssao_texture_view;
        }

        // Create SSAO bind group
        let ssao_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSAO Bind Group"),
            layout: &self.ssao_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.noise_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.point_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.repeat_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: self.ssao_params_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: self.camera_buffer.as_entire_binding(),
                },
            ],
        });

        // SSAO generation pass
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("SSAO Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.ssao_texture_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            render_pass.set_pipeline(&self.ssao_pipeline);
            render_pass.set_bind_group(0, &ssao_bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }

        // Apply blur passes if enabled
        if self.settings.blur_radius > 0 {
            self.apply_blur(device, encoder, depth_view);
        }

        &self.ssao_texture_view
    }

    /// Applies bilateral blur to the SSAO texture.
    fn apply_blur(&self, device: &Device, encoder: &mut CommandEncoder, depth_view: &TextureView) {
        // Create blur direction buffers
        let horizontal_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Blur Horizontal Buffer"),
            contents: bytemuck::bytes_of(&BlurDirection {
                direction: [1.0 / self.width as f32, 0.0],
                texel_size: [1.0 / self.width as f32, 1.0 / self.height as f32],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let vertical_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Blur Vertical Buffer"),
            contents: bytemuck::bytes_of(&BlurDirection {
                direction: [0.0, 1.0 / self.height as f32],
                texel_size: [1.0 / self.width as f32, 1.0 / self.height as f32],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        for _ in 0..self.settings.blur_radius {
            // Horizontal blur: ssao_texture -> blur_texture
            {
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Blur Horizontal Bind Group"),
                    layout: &self.blur_bind_group_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&self.ssao_texture_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(depth_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&self.point_sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: horizontal_buffer.as_entire_binding(),
                        },
                    ],
                });

                let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("SSAO Horizontal Blur Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.blur_texture_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                render_pass.set_pipeline(&self.blur_pipeline);
                render_pass.set_bind_group(0, &bind_group, &[]);
                render_pass.draw(0..3, 0..1);
            }

            // Vertical blur: blur_texture -> ssao_texture
            {
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Blur Vertical Bind Group"),
                    layout: &self.blur_bind_group_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&self.blur_texture_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(depth_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&self.point_sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: vertical_buffer.as_entire_binding(),
                        },
                    ],
                });

                let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("SSAO Vertical Blur Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.ssao_texture_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                render_pass.set_pipeline(&self.blur_pipeline);
                render_pass.set_bind_group(0, &bind_group, &[]);
                render_pass.draw(0..3, 0..1);
            }
        }
    }

    /// Returns a reference to the SSAO texture view.
    #[must_use]
    pub fn texture_view(&self) -> &TextureView {
        &self.ssao_texture_view
    }

    /// Returns the current settings.
    #[must_use]
    pub fn settings(&self) -> &SsaoSettings {
        &self.settings
    }

    /// Returns whether SSAO is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.settings.enabled
    }
}

/// Blur direction uniform data.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct BlurDirection {
    /// Blur direction (normalized screen-space).
    direction: [f32; 2],
    /// Texel size (1/width, 1/height).
    texel_size: [f32; 2],
}

/// Generates hemisphere sample points for SSAO.
///
/// The samples are distributed in a hemisphere oriented along +Z,
/// with more samples concentrated near the origin for better
/// close-range occlusion detection.
///
/// # Arguments
///
/// * `count` - Number of samples to generate (clamped to `MAX_SSAO_SAMPLES`)
///
/// # Returns
///
/// A vector of sample points as [x, y, z, w] where xyz is the direction
/// and w is unused.
#[must_use]
pub fn generate_hemisphere_samples(count: u32) -> Vec<[f32; 4]> {
    let count = count.min(MAX_SSAO_SAMPLES as u32) as usize;
    let mut samples = Vec::with_capacity(count);

    for i in 0..count {
        // Use Hammersley sequence for better distribution
        let xi = hammersley(i as u32, count as u32);

        // Generate point on hemisphere using cosine-weighted distribution
        let phi = 2.0 * std::f32::consts::PI * xi.0;
        let cos_theta = (1.0 - xi.1).sqrt();
        let sin_theta = (1.0 - cos_theta * cos_theta).sqrt();

        let x = sin_theta * phi.cos();
        let y = sin_theta * phi.sin();
        let z = cos_theta;

        // Scale sample to be more concentrated near the origin
        // This gives better close-range occlusion
        // The golden ratio spreads distances evenly over all directions. Using
        // the index directly would make all far samples point the same way.
        let scale = (i as f32 * 0.618_034).fract();
        let scale = lerp(0.1, 1.0, scale * scale);

        samples.push([x * scale, y * scale, z * scale, 0.0]);
    }

    samples
}

/// Creates the 4x4 noise texture with random rotation vectors.
///
/// The noise texture is used to rotate the sample kernel for each pixel,
/// which helps reduce banding artifacts in the SSAO result.
fn create_noise_texture(device: &Device, queue: &Queue) -> (Texture, TextureView) {
    let size = NOISE_TEXTURE_SIZE;
    let mut noise_data = Vec::with_capacity((size * size * 4) as usize);

    // Generate random rotation vectors in tangent space
    // We use a simple pseudo-random approach for reproducibility
    for i in 0..(size * size) {
        // Generate rotation around Z-axis (tangent plane)
        let angle = (i as f32 * 7.0 + 0.5) * 2.0 * std::f32::consts::PI / (size * size) as f32;
        let x = angle.cos();
        let y = angle.sin();

        // Store as normalized 2D rotation + unused channels
        // Convert to [0, 255] range for RGBA8 texture
        noise_data.push(((x * 0.5 + 0.5) * 255.0) as u8);
        noise_data.push(((y * 0.5 + 0.5) * 255.0) as u8);
        noise_data.push(0u8); // Z component (unused for 2D rotation)
        noise_data.push(255u8); // Alpha
    }

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("SSAO Noise Texture"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &noise_data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size * 4),
            rows_per_image: Some(size),
        },
        wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
    );

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    (texture, view)
}

/// Creates an SSAO output texture.
fn create_ssao_texture(device: &Device, width: u32, height: u32) -> (Texture, TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("SSAO Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    (texture, view)
}

/// Generates a 2D point from the Hammersley sequence.
fn hammersley(i: u32, n: u32) -> (f32, f32) {
    (i as f32 / n as f32, radical_inverse_vdc(i))
}

/// Computes the radical inverse in base 2 (Van der Corput sequence).
fn radical_inverse_vdc(mut bits: u32) -> f32 {
    bits = bits.rotate_right(16);
    bits = ((bits & 0x5555_5555) << 1) | ((bits & 0xAAAA_AAAA) >> 1);
    bits = ((bits & 0x3333_3333) << 2) | ((bits & 0xCCCC_CCCC) >> 2);
    bits = ((bits & 0x0F0F_0F0F) << 4) | ((bits & 0xF0F0_F0F0) >> 4);
    bits = ((bits & 0x00FF_00FF) << 8) | ((bits & 0xFF00_FF00) >> 8);

    bits as f32 * 2.328_306_4e-10 // 1.0 / 0x100000000
}

/// Linear interpolation between two values.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssao_settings_default() {
        let settings = SsaoSettings::default();
        assert_eq!(settings.radius, DEFAULT_SSAO_RADIUS);
        assert_eq!(settings.bias, DEFAULT_SSAO_BIAS);
        assert_eq!(settings.intensity, DEFAULT_SSAO_INTENSITY);
        assert_eq!(settings.sample_count, DEFAULT_SSAO_SAMPLE_COUNT);
        assert_eq!(settings.blur_radius, DEFAULT_BLUR_RADIUS);
        assert!(settings.enabled);
    }

    #[test]
    fn test_ssao_settings_presets() {
        let low = SsaoSettings::low_quality();
        let medium = SsaoSettings::medium_quality();
        let high = SsaoSettings::high_quality();

        assert!(low.sample_count < medium.sample_count);
        assert!(medium.sample_count < high.sample_count);
    }

    #[test]
    fn test_generate_hemisphere_samples() {
        let samples = generate_hemisphere_samples(32);
        assert_eq!(samples.len(), 32);

        for sample in &samples {
            // All samples should be in the positive Z hemisphere
            assert!(sample[2] >= 0.0, "Sample Z should be positive");

            // Samples should be normalized (or scaled down from normalized)
            let len =
                (sample[0] * sample[0] + sample[1] * sample[1] + sample[2] * sample[2]).sqrt();
            assert!(len <= 1.0 + 0.001, "Sample length should be <= 1.0");
            assert!(len >= 0.1 - 0.001, "Sample length should be >= 0.1");
        }
    }

    #[test]
    fn test_generate_hemisphere_samples_clamped() {
        let samples = generate_hemisphere_samples(100);
        assert_eq!(samples.len(), MAX_SSAO_SAMPLES);
    }

    #[test]
    fn test_hammersley_sequence() {
        let p0 = hammersley(0, 16);
        assert!((p0.0 - 0.0).abs() < 0.01);
        assert!((p0.1 - 0.0).abs() < 0.01);

        for i in 0..16 {
            let p = hammersley(i, 16);
            assert!(p.0 >= 0.0 && p.0 <= 1.0);
            assert!(p.1 >= 0.0 && p.1 <= 1.0);
        }
    }

    #[test]
    fn test_radical_inverse_vdc() {
        assert!((radical_inverse_vdc(0) - 0.0).abs() < 0.0001);
        assert!((radical_inverse_vdc(1) - 0.5).abs() < 0.0001);
        assert!((radical_inverse_vdc(2) - 0.25).abs() < 0.0001);
        assert!((radical_inverse_vdc(3) - 0.75).abs() < 0.0001);
    }

    #[test]
    fn test_lerp() {
        assert!((lerp(0.0, 1.0, 0.0) - 0.0).abs() < 0.0001);
        assert!((lerp(0.0, 1.0, 0.5) - 0.5).abs() < 0.0001);
        assert!((lerp(0.0, 1.0, 1.0) - 1.0).abs() < 0.0001);
        assert!((lerp(10.0, 20.0, 0.25) - 12.5).abs() < 0.0001);
    }

    #[test]
    fn test_ssao_params_size() {
        // Ensure the struct is properly aligned for GPU
        let size = std::mem::size_of::<SsaoParams>();
        assert_eq!(size % 16, 0, "SsaoParams should be 16-byte aligned");
    }

    #[test]
    fn test_ssao_camera_uniform_size() {
        let size = std::mem::size_of::<SsaoCameraUniform>();
        assert_eq!(size % 16, 0, "SsaoCameraUniform should be 16-byte aligned");
    }
}
