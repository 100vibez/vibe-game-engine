//! Draws the sky behind everything.

use wgpu::{BindGroupLayout, Device, RenderPipeline, TextureFormat, TextureViewDimension};

use crate::shader;

use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::work::{CountedDevice, CountedPass};

/// Clears the HDR image and draws the sky where no object is.
pub struct SkyboxPass {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
}

impl SkyboxPass {
    /// Creates the pass for an image and a depth buffer.
    #[must_use]
    pub fn new(device: &Device, format: TextureFormat, depth_format: TextureFormat) -> Self {
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Skybox"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let source = concat!(
            include_str!("../shaders/sky_table.wgsl"),
            include_str!("../shaders/skybox.wgsl")
        );
        let module = shader::create_shader_module(device, source, "Skybox");
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Skybox"),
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
                targets: &[Some(format.into())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, layout }
    }
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let types = [
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: TextureViewDimension::Cube,
            multisampled: false,
        },
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Skybox"),
        entries: &entries,
    })
}

impl Node for SkyboxPass {
    fn name(&self) -> &str {
        "skybox"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, res: &PassResources) -> Result<(), NodeError> {
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let hdr = res
            .targets
            .hdr
            .as_ref()
            .ok_or_else(|| missing("hdr_view"))?;
        let depth = res.targets.depth.as_ref();
        let depth = depth.ok_or_else(|| missing("depth_view"))?;
        let camera = &res.view()?.sky;
        let sky = res.sky_view.as_ref().ok_or_else(|| missing("sky_view"))?;
        let table = res.sky_table.as_ref().ok_or_else(|| missing("sky_table"))?;
        let sampler = res.ibl_prefilter_sampler.as_ref();
        let sampler = sampler.ok_or_else(|| missing("ibl_prefilter_sampler"))?;

        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Skybox"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(sky),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(table),
                },
            ],
        });
        let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Skybox"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: hdr,
                resolve_target: None,
                // The first pass that writes to the image.
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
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
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw_counted(0..3, 0..1);
        Ok(())
    }
}
