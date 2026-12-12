//! The GPU objects of [`super::ScreenText`], created once.

use super::atlas::Slot;
use super::{TextDraw, TextOutline};
use crate::work::prelude::*;

/// The shader that draws text on the screen.
pub(crate) const TEXT_SHADER: &str = include_str!("text.wgsl");

/// One glyph as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct GlyphInstance {
    pub(crate) rect: [f32; 4],
    pub(crate) atlas_origin: [f32; 2],
    pub(crate) outline: f32,
    /// The number of the text, for a text in the world.
    pub(crate) text: u32,
    pub(crate) color: [f32; 4],
    pub(crate) outline_color: [f32; 4],
}

impl GlyphInstance {
    /// A glyph of `draw`, whose picture is at `slot` of the atlas and whose top left corner is
    /// drawn at `place`. `own_color` is that of its part of the text, if it has one.
    pub(crate) fn new(
        own_color: Option<[f32; 4]>,
        draw: &TextDraw<'_>,
        slot: Slot,
        place: [f32; 2],
        widest_outline: f32,
    ) -> Self {
        let outline = draw.outline.unwrap_or(TextOutline {
            width: 0.0,
            color: [0.0; 4],
        });
        Self {
            rect: [place[0], place[1], slot.width as f32, slot.height as f32],
            atlas_origin: [slot.x as f32, slot.y as f32],
            outline: outline.width.clamp(0.0, widest_outline),
            text: 0,
            color: own_color.unwrap_or(draw.color),
            outline_color: outline.color,
        }
    }

    /// The same glyph, as one of the text with this number.
    pub(crate) fn of_text(self, text: u32) -> Self {
        Self { text, ..self }
    }
}

const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 5] = [
    attribute(0, 0, wgpu::VertexFormat::Float32x4),
    attribute(1, 16, wgpu::VertexFormat::Float32x2),
    attribute(4, 24, wgpu::VertexFormat::Float32),
    attribute(2, 32, wgpu::VertexFormat::Float32x4),
    attribute(3, 48, wgpu::VertexFormat::Float32x4),
];

const WORLD_INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 6] = {
    let [rect, atlas, outline, color, outline_color] = INSTANCE_ATTRIBUTES;
    let text = attribute(5, 28, wgpu::VertexFormat::Uint32);
    [rect, atlas, outline, color, outline_color, text]
};

/// How the shader of texts in the world reads a [`GlyphInstance`].
pub(crate) const WORLD_GLYPH_LAYOUT: wgpu::VertexBufferLayout<'static> =
    glyph_layout(&WORLD_INSTANCE_ATTRIBUTES);

const fn glyph_layout(attributes: &[wgpu::VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GlyphInstance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes,
    }
}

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

/// The objects that do not change while text is drawn.
pub(crate) struct TextPipeline {
    pub(crate) pipeline: wgpu::RenderPipeline,
    pub(crate) atlas: wgpu::Texture,
    pub(crate) screen: wgpu::Buffer,
    pub(crate) bind_group: wgpu::BindGroup,
}

impl TextPipeline {
    /// The number of GPU objects that [`Self::new`] creates, for the counters.
    pub(crate) const OBJECTS: u64 = 8;

    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, atlas_size: u32) -> Self {
        let layout = bind_group_layout(device);
        let atlas = atlas_texture(device, "Text Atlas", atlas_size);
        let view = atlas.create_view(&wgpu::TextureViewDescriptor::default());
        let screen = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Text Screen"),
            contents: bytemuck::bytes_of(&[1.0f32; 4]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Text Bind Group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: screen.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });
        Self {
            pipeline: render_pipeline(device, &layout, format),
            atlas,
            screen,
            bind_group,
        }
    }
}

/// A texture for the pictures or the distance fields of glyphs, one byte for each texel.
pub(super) fn atlas_texture(device: &wgpu::Device, label: &str, size: u32) -> wgpu::Texture {
    device.make_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Text Bind Group Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

fn render_pipeline(
    device: &wgpu::Device,
    bind_group_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Text Pipeline Layout"),
        bind_group_layouts: &[Some(bind_group_layout)],
        immediate_size: 0,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Text Shader"),
        source: wgpu::ShaderSource::Wgsl(TEXT_SHADER.into()),
    });
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Text Pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[Some(glyph_layout(&INSTANCE_ATTRIBUTES))],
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
