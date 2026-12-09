//! Brings the light of the picture from the size that is drawn to the size of the display.
//!
//! Everything up to temporal anti-aliasing is drawn at the render size; exposure, bloom, tone
//! mapping and the interface work at the size of the display. With the same size for both,
//! this pass is not in the frame.

use wgpu::{BindGroupLayout, Device, RenderPipeline, Sampler};

use super::frame_settings::FrameSettings;
use super::node::{resources, Node, NodeContext, NodeError, PassResources};
use super::opaque_pass::HDR_FORMAT;
use crate::shader;
use crate::work::{CountedDevice, CountedPass};

/// Which picture the pass brings to the size of the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleSource {
    /// The picture after temporal anti-aliasing. Always runs.
    Frame,
    /// A debug view, which is drawn at the render size after the picture. Runs only while
    /// a debug view is shown.
    DebugView,
}

/// Copies the light at the render size into the light at the size of the display.
pub struct ScalePass {
    source: ScaleSource,
    enabled: bool,
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    sampler: Sampler,
}

impl ScalePass {
    /// Creates the pass.
    #[must_use]
    pub fn new(device: &Device, source: ScaleSource) -> Self {
        let module = shader::create_shader_module(
            device,
            include_str!("../shaders/scale.wgsl"),
            "Scale to Display",
        );
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Scale to Display"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let target = wgpu::ColorTargetState {
            format: HDR_FORMAT,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        };
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Scale to Display"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(target)],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Scale to Display"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            source,
            enabled: source == ScaleSource::Frame,
            pipeline,
            layout,
            sampler,
        }
    }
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
        if !self.enabled {
            return Ok(());
        }
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let source = resources.hdr_view.as_ref().ok_or_else(|| missing("hdr"))?;
        // The builder gives this pass the light at the size of the display as its target.
        let target = resources.surface_view.as_ref();
        let target = target.ok_or_else(|| missing("display"))?;
        let group = ctx.device.make_bind_group(&wgpu::BindGroupDescriptor {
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
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw_counted(0..3, 0..1);
        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &FrameSettings) {
        self.enabled = match self.source {
            ScaleSource::Frame => true,
            ScaleSource::DebugView => settings.config.debug.mode.is_some(),
        };
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::HDR_COLOR]
    }
}
