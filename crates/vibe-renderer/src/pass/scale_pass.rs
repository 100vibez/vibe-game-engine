//! Brings the light of the picture from the size that is drawn to the size of the display.
//!
//! Everything up to temporal anti-aliasing is drawn at the render size; exposure, bloom, tone
//! mapping and the interface work at the size of the display. With the same size for both,
//! this pass is not in the frame.

use wgpu::{BindGroupLayout, Device, RenderPipeline, Sampler};

use super::node::{Node, NodeContext, NodeError, PassResources};
use super::opaque_pass::HDR_FORMAT;
use crate::shader;
use crate::work::{CountedDevice, CountedPass};

/// Copies the light at the render size into the light at the size of the display.
///
/// It brings the picture after temporal anti-aliasing to the size of the display, or a debug
/// view, which is drawn at the render size after the picture.
pub struct ScalePass {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    sampler: Sampler,
    framed: Option<Framed>,
}

/// Where the picture goes in the display when it does not fill it: a fixed view
/// ([`Smoothing::FixedView`](crate::Smoothing::FixedView)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framed {
    /// The left, the top, the width and the height of the picture, in pixels of the display.
    pub rect: [f32; 4],
    /// The light around the picture, linear red, green and blue.
    pub border: [f64; 3],
    /// Whether each pixel of the display shows the nearest pixel of the picture. Otherwise the
    /// four nearest are mixed.
    pub nearest: bool,
}

impl ScalePass {
    /// Creates the pass. Without `framed` the picture fills the display, with a linear filter.
    #[must_use]
    pub fn new(device: &Device, framed: Option<Framed>) -> Self {
        let module = shader::create_shader_module(
            device,
            include_str!("../shaders/scale.wgsl"),
            "Scale to Display",
        );
        let layout = create_layout(device);
        let nearest = framed.is_some_and(|framed| framed.nearest);
        let fragment = if nearest { "fs_nearest" } else { "fs_main" };
        let pipeline = create_pipeline(device, &module, &layout, fragment);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Scale to Display"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            sampler,
            framed,
        }
    }
}

/// The pipeline that draws with the fragment shader `fragment`.
fn create_pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    layout: &BindGroupLayout,
    fragment: &str,
) -> RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Scale to Display"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let target = wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    };
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Scale to Display"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &[Some(target)],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let entries: Vec<_> = (0..)
        .zip([texture, sampler])
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Scale to Display"),
        entries: &entries,
    })
}

impl Node for ScalePass {
    fn name(&self) -> &str {
        "scale"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let source = resources
            .targets
            .hdr
            .as_ref()
            .ok_or_else(|| missing("hdr"))?;
        // The builder gives this pass the light at the size of the display as its target.
        let target = resources.targets.surface.as_ref();
        let target = target.ok_or_else(|| missing("display"))?;
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Scale to Display"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Scale to Display"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(self.clear()),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(Framed {
            rect: [x, y, width, height],
            ..
        }) = self.framed
        {
            pass.set_viewport(x, y, width, height, 0.0, 1.0);
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw_counted(0..3, 0..1);
        Ok(())
    }
}

impl ScalePass {
    /// What the display holds where the picture is not.
    fn clear(&self) -> wgpu::Color {
        let [r, g, b] = self.framed.map_or([0.0; 3], |framed| framed.border);
        wgpu::Color { r, g, b, a: 1.0 }
    }
}
