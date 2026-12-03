//! Overdraw Debug Pass for visualizing fragment overdraw.
//!
//! This pass renders geometry with additive blending to visualize overdraw.

use wgpu::{
    BindGroup, BindGroupLayout, Color, Device, LoadOp, Operations, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipeline, StoreOp, TextureFormat,
};

use crate::settings::{DebugVisualization, RenderSettings};
use crate::shader;
use crate::vertex::Vertex;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Embedded overdraw debug shader source.
pub const OVERDRAW_DEBUG_SHADER: &str = include_str!("../shaders/overdraw_debug.wgsl");

struct OverdrawDebugPipeline {
    pipeline: RenderPipeline,
    camera_bind_group_layout: BindGroupLayout,
    model_bind_group_layout: BindGroupLayout,
}

impl OverdrawDebugPipeline {
    fn new(device: &Device, output_format: TextureFormat, depth_format: TextureFormat) -> Self {
        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Overdraw Debug Camera Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let model_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Overdraw Debug Model Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Overdraw Debug Pipeline Layout"),
            bind_group_layouts: &[
                Some(&camera_bind_group_layout),
                Some(&model_bind_group_layout),
            ],
            immediate_size: 0,
        });

        let shader_module =
            shader::create_shader_module(device, OVERDRAW_DEBUG_SHADER, "Overdraw Debug Shader");

        let blend_state = wgpu::BlendState {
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
        };

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Overdraw Debug Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[Some(Vertex::desc())],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: Some(blend_state),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: Some(false),
                // Count surfaces that are hidden behind others too
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            camera_bind_group_layout,
            model_bind_group_layout,
        }
    }

    fn create_camera_bind_group(&self, device: &Device, buffer: &wgpu::Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Overdraw Debug Camera Bind Group"),
            layout: &self.camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    fn create_model_bind_group(&self, device: &Device, buffer: &wgpu::Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Overdraw Debug Model Bind Group"),
            layout: &self.model_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }
}

/// Pass that visualizes overdraw with additive blending.
pub struct OverdrawDebugPass {
    enabled: bool,
    pipeline: OverdrawDebugPipeline,
}

impl OverdrawDebugPass {
    /// Creates a new overdraw debug pass.
    #[must_use]
    pub fn new(device: &Device, output_format: TextureFormat, depth_format: TextureFormat) -> Self {
        Self {
            enabled: false,
            pipeline: OverdrawDebugPipeline::new(device, output_format, depth_format),
        }
    }

    fn refresh_from_settings(&mut self, settings: &RenderSettings) {
        self.enabled = matches!(settings.debug_mode, Some(DebugVisualization::Overdraw));
    }
}

impl Node for OverdrawDebugPass {
    fn name(&self) -> &'static str {
        "overdraw_debug"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !matches!(
            resources.settings.debug_mode,
            Some(DebugVisualization::Overdraw)
        ) {
            return Ok(());
        }

        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource(resources::HDR_COLOR.into()))?;
        let depth_view = resources
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource(resources::DEPTH.into()))?;

        let camera_buffer = resources
            .get_buffer(resources::CAMERA)
            .ok_or_else(|| NodeError::MissingResource("camera buffer".into()))?;
        let camera_bind_group = self
            .pipeline
            .create_camera_bind_group(ctx.device, camera_buffer.as_ref());

        let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Overdraw Debug Pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr_view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        if resources.draw_calls.is_empty() {
            return Ok(());
        }

        pass.set_pipeline(&self.pipeline.pipeline);
        pass.set_bind_group(0, &camera_bind_group, &[]);

        for draw_call in &resources.draw_calls {
            let model_bind_group = self
                .pipeline
                .create_model_bind_group(ctx.device, &draw_call.model_buffer);
            pass.set_bind_group(1, &model_bind_group, &[]);
            pass.set_vertex_buffer(0, draw_call.vertex_buffer.slice(..));
            pass.set_index_buffer(draw_call.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..draw_call.index_count, 0, 0..1);
        }

        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &RenderSettings) {
        self.refresh_from_settings(settings);
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}
