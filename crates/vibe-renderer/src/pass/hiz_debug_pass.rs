//! HiZ Debug Pass for visualizing depth pyramid levels.
//!
//! This pass renders a fullscreen debug view of the HiZ pyramid to the HDR target.

use bytemuck::{Pod, Zeroable};
use wgpu::{
    util::DeviceExt, BindGroup, BindGroupLayout, Buffer, BufferUsages, Color, Device, LoadOp,
    Operations, Queue, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline, StoreOp,
    TextureFormat, TextureView,
};

use super::frame_settings::FrameSettings;
use crate::pipeline_config::DebugVisualization;
use crate::shader;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Embedded HiZ debug shader source.
pub const HIZ_DEBUG_SHADER: &str = include_str!("../shaders/hiz_debug.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct HizDebugParams {
    mip_level: u32,
    _padding: [u32; 3],
}

struct HizDebugPipeline {
    pipeline: RenderPipeline,
    bind_group_layout: BindGroupLayout,
    params_buffer: Buffer,
}

impl HizDebugPipeline {
    fn new(device: &Device, output_format: TextureFormat) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HiZ Debug Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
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

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HiZ Debug Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let shader = shader::create_shader_module(device, HIZ_DEBUG_SHADER, "HiZ Debug Shader");

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("HiZ Debug Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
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

        let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("HiZ Debug Params Buffer"),
            contents: bytemuck::bytes_of(&HizDebugParams {
                mip_level: 0,
                _padding: [0; 3],
            }),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });

        Self {
            pipeline,
            bind_group_layout,
            params_buffer,
        }
    }

    fn write_params(&self, queue: &Queue, mip_level: u32) {
        let params = HizDebugParams {
            mip_level,
            _padding: [0; 3],
        };
        queue.write_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));
    }

    fn create_bind_group(&self, device: &Device, hiz_view: &TextureView) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HiZ Debug Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hiz_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.params_buffer.as_entire_binding(),
                },
            ],
        })
    }
}

/// Pass that visualizes HiZ pyramid levels.
pub struct HizDebugPass {
    enabled: bool,
    pipeline: HizDebugPipeline,
}

impl HizDebugPass {
    /// Creates a new HiZ debug pass.
    #[must_use]
    pub fn new(device: &Device, output_format: TextureFormat) -> Self {
        Self {
            enabled: false,
            pipeline: HizDebugPipeline::new(device, output_format),
        }
    }

    fn refresh_from_settings(&mut self, settings: &FrameSettings) {
        self.enabled = matches!(settings.config.debug.mode, Some(DebugVisualization::HiZ));
    }
}

impl Node for HizDebugPass {
    fn name(&self) -> &'static str {
        "hiz_debug"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !matches!(
            resources.settings.config.debug.mode,
            Some(DebugVisualization::HiZ)
        ) {
            return Ok(());
        }

        let hiz_arc = match resources.get_texture(resources::HIZ_PYRAMID) {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping HiZ debug pass: hiz_pyramid not available");
                return Ok(());
            }
        };
        let hiz_view: &wgpu::TextureView = &hiz_arc;

        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource(resources::HDR_COLOR.into()))?;

        let pipeline = &self.pipeline;

        pipeline.write_params(ctx.queue, resources.settings.config.debug.hiz_mip);
        let bind_group = pipeline.create_bind_group(ctx.device, hiz_view);

        let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("HiZ Debug Pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr_view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);

        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &FrameSettings) {
        self.refresh_from_settings(settings);
    }

    fn on_resize(&mut self, _width: u32, _height: u32, _device: &Device) {}

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::HIZ_PYRAMID]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::HDR_COLOR]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}
