//! How far the texts are, for the lens of the camera (REQ-RND-099).
//!
//! The texts themselves are blended and leave the depth as it is, so a lens would blur them as
//! much as what is behind them. They are drawn once more here, after the last of them, into the
//! depth alone.

use wgpu::{Device, RenderPipeline};

use super::{Layouts, WorldTextSettings};
use crate::pbr::SurfaceEntry;
use crate::shader;
use crate::text::{WorldTextFrame, WORLD_GLYPH_LAYOUT};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass};

/// The bind groups that the depth needs: the camera, and the texts.
const GROUPS: [u32; 2] = [0, 2];

pub(super) fn pipeline(
    device: &Device,
    settings: WorldTextSettings,
    layouts: &Layouts,
) -> RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("World Text Depth"),
        bind_group_layouts: &[Some(&layouts.camera), None, Some(&layouts.text)],
        immediate_size: 0,
    });
    let source = settings.shader.source(SurfaceEntry::Text);
    let module = shader::create_shader_module(device, &source, "World Text Depth");
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("World Text Depth"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_text"),
            buffers: &[Some(WORLD_GLYPH_LAYOUT)],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_depth"),
            targets: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: settings.depth_format,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn draw(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &RenderPipeline,
    (depth, texts): (&wgpu::TextureView, &WorldTextFrame),
    groups: &[(u32, wgpu::BindGroup)],
) {
    let mut pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("World Text Depth"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    for (index, group) in groups.iter().filter(|(index, _)| GROUPS.contains(index)) {
        pass.set_bind_group(*index, group, &[]);
    }
    pass.set_vertex_buffer(0, texts.glyphs.slice(..));
    pass.set_pipeline(pipeline);
    for run in texts.runs.iter() {
        pass.draw_counted(0..6, run.glyphs.clone());
    }
}
