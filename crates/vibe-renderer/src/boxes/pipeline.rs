//! The GPU objects of [`super::ScreenBoxes`], created once.

use super::BoxDraw;
use crate::work::prelude::*;

/// The shader that draws boxes on the screen.
const BOX_SHADER: &str = include_str!("boxes.wgsl");

/// One box as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct BoxInstance {
    rect: [f32; 4],
    color: [f32; 4],
    border_color: [f32; 4],
    /// The width of the border and the radius of the corners.
    shape: [f32; 2],
}

impl BoxInstance {
    pub(super) fn new(draw: &BoxDraw) -> Self {
        let (width, border_color) = draw.border.map_or((0.0, [0.0; 4]), |border| {
            (border.width.max(0.0), border.color)
        });
        Self {
            rect: draw.rect,
            color: draw.color,
            border_color,
            shape: [width, draw.corner.max(0.0)],
        }
    }
}

const ATTRIBUTES: [wgpu::VertexAttribute; 4] = [
    attribute(0, 0, wgpu::VertexFormat::Float32x4),
    attribute(1, 16, wgpu::VertexFormat::Float32x4),
    attribute(2, 32, wgpu::VertexFormat::Float32x4),
    attribute(3, 48, wgpu::VertexFormat::Float32x2),
];

const fn attribute(
    shader_location: u32,
    offset: wgpu::BufferAddress,
    format: wgpu::VertexFormat,
) -> wgpu::VertexAttribute {
    wgpu::VertexAttribute {
        format,
        offset,
        shader_location,
    }
}

/// The objects that do not change while boxes are drawn.
pub(super) struct BoxPipeline {
    pub(super) pipeline: wgpu::RenderPipeline,
    pub(super) screen: wgpu::Buffer,
    pub(super) bind_group: wgpu::BindGroup,
}

impl BoxPipeline {
    /// The number of GPU objects that [`Self::new`] creates, for the counters.
    pub(super) const OBJECTS: u64 = 3;

    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = bind_group_layout(device);
        let screen = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Box Screen"),
            contents: bytemuck::bytes_of(&[1.0f32; 4]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Box Bind Group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen.as_entire_binding(),
            }],
        });
        Self {
            pipeline: render_pipeline(device, &layout, format),
            screen,
            bind_group,
        }
    }
}

fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Box Bind Group Layout"),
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
    })
}

fn render_pipeline(
    device: &wgpu::Device,
    bind_group_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Box Pipeline Layout"),
        bind_group_layouts: &[Some(bind_group_layout)],
        immediate_size: 0,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Box Shader"),
        source: wgpu::ShaderSource::Wgsl(BOX_SHADER.into()),
    });
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Box Pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<BoxInstance>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &ATTRIBUTES,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
