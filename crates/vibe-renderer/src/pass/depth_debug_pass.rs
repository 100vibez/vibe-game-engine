//! Depth Debug Pass for visualizing the depth buffer.

use wgpu::{
    BindGroup, BindGroupLayout, Color, Device, LoadOp, Operations, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipeline, StoreOp, TextureFormat, TextureView,
};

use super::frame_settings::FrameSettings;
use crate::pipeline_config::DebugVisualization;
use crate::shader;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Embedded depth debug shader source.
pub const DEPTH_DEBUG_SHADER: &str = include_str!("../shaders/depth_debug.wgsl");

struct DepthDebugPipeline {
    pipeline: RenderPipeline,
    bind_group_layout: BindGroupLayout,
}

impl DepthDebugPipeline {
    fn new(device: &Device, output_format: TextureFormat) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Depth Debug Bind Group Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Depth Debug Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let shader = shader::create_shader_module(device, DEPTH_DEBUG_SHADER, "Depth Debug Shader");

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Depth Debug Pipeline"),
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

        Self {
            pipeline,
            bind_group_layout,
        }
    }

    fn create_bind_group(&self, device: &Device, depth_view: &TextureView) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Depth Debug Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(depth_view),
            }],
        })
    }
}

/// Pass that visualizes the depth buffer.
pub struct DepthDebugPass {
    enabled: bool,
    pipeline: DepthDebugPipeline,
}

impl DepthDebugPass {
    /// Creates a new depth debug pass.
    #[must_use]
    pub fn new(device: &Device, output_format: TextureFormat) -> Self {
        Self {
            enabled: false,
            pipeline: DepthDebugPipeline::new(device, output_format),
        }
    }

    fn refresh_from_settings(&mut self, settings: &FrameSettings) {
        self.enabled = matches!(settings.config.debug.mode, Some(DebugVisualization::Depth));
    }
}

impl Node for DepthDebugPass {
    fn name(&self) -> &'static str {
        "depth_debug"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !matches!(
            resources.settings.config.debug.mode,
            Some(DebugVisualization::Depth)
        ) {
            return Ok(());
        }

        let depth_view = resources
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource(resources::DEPTH.into()))?;

        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource(resources::HDR_COLOR.into()))?;

        let bind_group = self.pipeline.create_bind_group(ctx.device, depth_view);

        let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Depth Debug Pass"),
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

        pass.set_pipeline(&self.pipeline.pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);

        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &FrameSettings) {
        self.refresh_from_settings(settings);
    }

    fn on_resize(&mut self, _width: u32, _height: u32, _device: &Device) {}

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::DEPTH]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::HDR_COLOR]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}
