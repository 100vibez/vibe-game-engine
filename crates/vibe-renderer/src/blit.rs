//! Simple blit pipeline for copying textures with tonemapping.
//!
//! This module provides a lightweight pipeline for blitting HDR textures
//! to the display surface with basic ACES tonemapping.

use crate::pass::KeptBindGroups;
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass, CountedQueue};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, Device, Queue, RenderPipeline, Sampler, TextureFormat,
    TextureView,
};

/// Embedded blit shader source.
pub const BLIT_SHADER: &str = include_str!("shaders/blit.wgsl");

/// Parameters for the blit operation.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BlitParams {
    /// Exposure multiplier (default: 1.0).
    pub exposure: f32,
    /// Gamma correction value (default: 2.2, but typically unused with sRGB output).
    pub gamma: f32,
    /// Whether to apply tonemapping (1 = on, 0 = off).
    pub apply_tonemap: u32,
    /// Padding for 16-byte alignment.
    _padding: u32,
}

impl Default for BlitParams {
    fn default() -> Self {
        Self {
            exposure: 1.0,
            gamma: 2.2,
            apply_tonemap: 1,
            _padding: 0,
        }
    }
}

/// Pipeline for blitting textures to the screen with tonemapping.
pub struct BlitPipeline {
    /// The render pipeline.
    pipeline: RenderPipeline,
    /// Bind group layout for the blit operation.
    bind_group_layout: BindGroupLayout,
    /// Sampler for texture sampling.
    sampler: Sampler,
    /// Uniform buffer for blit parameters.
    params_buffer: Buffer,
    /// Current parameters.
    params: BlitParams,
}

impl BlitPipeline {
    /// Creates a new blit pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `output_format` - The format of the output surface
    pub fn new(device: &Device, output_format: TextureFormat) -> Self {
        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blit Bind Group Layout"),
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
            label: Some("Blit Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Create shader module
        let shader = shader_module!(device, "blit.wgsl", "Blit Shader");

        // Create render pipeline
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Blit Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[], // No vertex buffers - using vertex_index
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None, // No culling for fullscreen triangle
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
            label: Some("Blit Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        // Create params buffer
        let params = BlitParams::default();
        let params_buffer = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Blit Params Buffer"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        Self {
            pipeline,
            bind_group_layout,
            sampler,
            params_buffer,
            params,
        }
    }

    /// A pipeline that copies pictures of the format `format` as they are.
    #[must_use]
    pub fn for_copies(device: &Device, format: TextureFormat) -> Self {
        let mut pipeline = Self::new(device, format);
        pipeline.set_apply_tonemap(false);
        pipeline
    }

    /// Draws `source` over the whole of `target`, stretched when their sizes differ. For a
    /// copy outside of the passes of a frame.
    pub fn draw_over(
        &self,
        (device, queue): (&Device, &Queue),
        encoder: &mut wgpu::CommandEncoder,
        source: &TextureView,
        target: &TextureView,
    ) {
        let mut groups = KeptBindGroups::new(device);
        self.blit(encoder, queue, &mut groups, source, target);
    }

    /// Sets the exposure value.
    pub fn set_exposure(&mut self, exposure: f32) {
        self.params.exposure = exposure;
    }

    /// Enables or disables tonemapping during blit.
    pub fn set_apply_tonemap(&mut self, enabled: bool) {
        self.params.apply_tonemap = u32::from(enabled);
    }

    /// Returns the current exposure value.
    pub fn exposure(&self) -> f32 {
        self.params.exposure
    }

    /// The bind group for a source texture.
    fn bind_group(&self, groups: &mut KeptBindGroups, source_view: &TextureView) -> BindGroup {
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Blit Bind Group"),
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

    /// Blits the source texture to the target with tonemapping.
    ///
    /// # Arguments
    ///
    /// * `encoder` - The command encoder
    /// * `queue` - The queue for buffer updates
    /// * `groups` - The bind groups that the pass keeps
    /// * `source_view` - The source HDR texture view
    /// * `target_view` - The target surface view
    pub(crate) fn blit(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &Queue,
        groups: &mut KeptBindGroups,
        source_view: &TextureView,
        target_view: &TextureView,
    ) {
        // Update params buffer
        queue.upload_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&self.params));

        let bind_group = self.bind_group(groups, source_view);

        // Begin render pass
        let mut render_pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Blit Pass"),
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

        // Draw fullscreen triangle
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &bind_group, &[]);
        render_pass.draw_counted(0..3, 0..1);
    }
}
