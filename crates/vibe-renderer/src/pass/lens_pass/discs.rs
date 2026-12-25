//! The exact discs of bright pixels behind the focus.

use wgpu::util::BufferInitDescriptor;
use wgpu::{BindGroupLayout, Buffer, BufferUsages, Device, RenderPipeline, TextureView};

use crate::pass::opaque_pass::HDR_FORMAT;
use crate::pass::NodeContext;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// How many discs a frame can have. When more are wanted, the gather takes over.
const MOST: u64 = 32_768;
/// The size of `Disc` in the shaders.
const DISC_BYTES: u64 = 32;

/// `DiscWork` before the first frame: no pixel yet, and all of the light of the first ones goes
/// to their discs.
const FIRST_WORK: [u32; 8] = [6, 0, 0, 0, 0, 1.0_f32.to_bits(), 0, 0];

/// Draws the discs that the step `halve` listed.
pub(super) struct Discs {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    /// The discs, and the arguments of their draw (`DiscWork` in the shader).
    pub list: Buffer,
    pub work: Buffer,
}

impl Discs {
    pub fn new(device: &Device) -> Self {
        let module = shader_module!(device, "lens_discs.wgsl", "Lens Discs");
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let target = wgpu::ColorTargetState {
            format: HDR_FORMAT,
            blend: Some(wgpu::BlendState {
                color: add,
                alpha: add,
            }),
            write_mask: wgpu::ColorWrites::COLOR,
        };
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Lens Discs"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(target)],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            layout: pipeline.get_bind_group_layout(0),
            pipeline,
            list: device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Lens Discs"),
                size: MOST * DISC_BYTES,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            }),
            work: device.make_buffer_init(&BufferInitDescriptor {
                label: Some("Lens Discs"),
                contents: bytemuck::cast_slice(&FIRST_WORK),
                usage: BufferUsages::STORAGE | BufferUsages::INDIRECT,
            }),
        }
    }

    /// Adds the discs to `gathered`. `hiding` is what may hide them: the layer behind the focus,
    /// the one before it, the same gathered, and the tiles.
    pub fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        (params, nearest): (&Buffer, &wgpu::Sampler),
        hiding: [&TextureView; 4],
        gathered: &TextureView,
    ) {
        let bindings = [params.as_entire_binding(), self.list.as_entire_binding()];
        let views = hiding.map(wgpu::BindingResource::TextureView);
        let sampler = wgpu::BindingResource::Sampler(nearest);
        let entries: Vec<_> = (0..)
            .zip(bindings.into_iter().chain(views).chain([sampler]))
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Lens Discs"),
            layout: &self.layout,
            entries: &entries,
        });
        let over = wgpu::RenderPassColorAttachment {
            view: gathered,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        };
        let mut pass = ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Lens Discs"),
            color_attachments: &[Some(over)],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw_indirect(&self.work, 0);
    }
}
