//! Makes a side of the drawn cube from its picture of twice the size (`probe_side.wgsl`).

use wgpu::{BindGroup, BindGroupLayout, CommandEncoder, Device, RenderPipeline, TextureView};

use crate::sky::draw_into;
use crate::work::CountedDevice;

/// The pipeline, and the picture that it reads once it is there.
pub(super) struct Shrink {
    layout: BindGroupLayout,
    pipeline: RenderPipeline,
    group: Option<BindGroup>,
}

impl Shrink {
    pub fn new(device: &Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Reflection Probe Side"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Reflection Probe Side"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = shader_module!(device, "probe_side.wgsl", "Reflection Probe Side");
        let pipeline =
            super::filter::filter_pipeline(device, (&pipeline_layout, &module), "fs_main");
        Self {
            layout,
            pipeline,
            group: None,
        }
    }

    /// The picture is another one.
    pub fn forget(&mut self) {
        self.group = None;
    }

    /// Makes `side` from `large`.
    pub fn run(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        (large, side): (&TextureView, &TextureView),
    ) {
        let group = self.group.get_or_insert_with(|| {
            device.make_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Reflection Probe Side"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(large),
                }],
            })
        });
        draw_into(encoder, &self.pipeline, side, group, 0..1);
    }
}
