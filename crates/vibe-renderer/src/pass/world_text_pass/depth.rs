//! How far the texts are, for the lens of the camera (REQ-RND-099).
//!
//! The texts themselves are blended and leave the depth as it is, so a lens would blur them as
//! much as what is behind them. They are drawn once more here, after the last of them, into the
//! depth alone.

use glam::Vec3;
use wgpu::{Device, RenderPipeline};

use super::{Layouts, WorldTextSettings};
use crate::pass::PassResources;
use crate::pbr::SurfaceEntry;
use crate::shader;
use crate::text::{WorldTextFrame, WORLD_GLYPH_LAYOUT};
use crate::work::{CountedDevice, CountedPass};

/// The bind groups that the depth needs: the camera, and the texts.
const GROUPS: [u32; 2] = [0, 2];

/// The depth that the lens is focused at.
pub(super) fn of_focus(resources: &PassResources) -> f32 {
    let focus = resources.lens.map_or(1.0, |lens| lens.focus);
    let place = Vec3::new(0.0, 0.0, -focus);
    let depth = resources
        .camera_projection_unjittered
        .project_point3(place)
        .z;
    depth.clamp(0.0, 1.0)
}

/// For the texts that solid objects hide, and for those in front of everything.
pub(super) fn pipelines(
    device: &Device,
    settings: WorldTextSettings,
    layouts: &Layouts,
) -> [RenderPipeline; 2] {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("World Text Depth"),
        bind_group_layouts: &[Some(&layouts.camera), None, Some(&layouts.text)],
        immediate_size: 0,
    });
    let source = settings.shader.source(SurfaceEntry::Text);
    let module = shader::create_shader_module(device, &source, "World Text Depth");
    let choices = [
        ("fs_depth", wgpu::CompareFunction::Less),
        ("fs_depth_in_front", wgpu::CompareFunction::Always),
    ];
    choices.map(|(entry, compare)| {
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
                entry_point: Some(entry),
                targets: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: settings.depth_format,
                depth_write_enabled: Some(true),
                depth_compare: Some(compare),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    })
}

pub(super) fn draw(
    encoder: &mut wgpu::CommandEncoder,
    pipelines: &[RenderPipeline; 2],
    (depth, texts): (&wgpu::TextureView, &WorldTextFrame),
    groups: &[(u32, wgpu::BindGroup)],
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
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
    for pipeline in pipelines {
        pass.set_pipeline(pipeline);
        for run in texts.runs.iter() {
            pass.draw_counted(0..6, run.glyphs.clone());
        }
    }
}
