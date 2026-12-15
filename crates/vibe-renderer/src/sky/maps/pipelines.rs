//! The pipelines that draw the maps and the tables of the sky, and the drawing of one face.

use std::ops::Range;

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, CommandEncoder, Device, RenderPipeline, Sampler,
    TextureView, TextureViewDimension,
};

use super::cube_map::CubeMap;
use super::FORMAT;
use crate::shader;
use crate::work::{CountedDevice, CountedPass};

/// What the shader reads, besides its numbers.
pub(super) struct Inputs<'a> {
    pub picture: &'a TextureView,
    pub sky: &'a TextureView,
    pub sampler: &'a Sampler,
    /// The tables of the air: the transmittance, the light scattered more than once, and
    /// the light of the sky on the ground.
    pub tables: [&'a TextureView; 3],
    pub table_sampler: &'a Sampler,
}

pub(super) struct Pipelines {
    layout: BindGroupLayout,
    pub sky: RenderPipeline,
    pub half: RenderPipeline,
    pub matt: RenderPipeline,
    pub mirrored: RenderPipeline,
    pub transmittance: RenderPipeline,
    pub multiple: RenderPipeline,
    pub ground: RenderPipeline,
    /// Draws the table of the sky seen from the ground.
    pub table: RenderPipeline,
}

impl Pipelines {
    pub fn new(device: &Device) -> Self {
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Sky Maps"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let source = concat!(
            include_str!("../../shaders/atmosphere.wgsl"),
            include_str!("../../shaders/sky_table.wgsl"),
            include_str!("../../shaders/sky_maps.wgsl"),
            include_str!("../../shaders/cube_filter.wgsl")
        );
        let module = shader::create_shader_module(device, source, "Sky Maps");
        let pipeline = |entry_point| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry_point),
                    targets: &[Some(FORMAT.into())],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            sky: pipeline("fs_sky"),
            half: pipeline("fs_half"),
            matt: pipeline("fs_matt"),
            mirrored: pipeline("fs_mirrored"),
            transmittance: pipeline("fs_transmittance"),
            multiple: pipeline("fs_multiple"),
            ground: pipeline("fs_ground"),
            table: pipeline("fs_table"),
            layout,
        }
    }

    /// The bindings of a drawing: the numbers in `params`, and `inputs`. They are kept as
    /// long as their textures, so that drawing the sky again makes no new objects.
    pub fn bind_group(&self, device: &Device, params: &Buffer, inputs: &Inputs<'_>) -> BindGroup {
        use wgpu::BindingResource::{Sampler, TextureView};
        let bindings = [
            params.as_entire_binding(),
            TextureView(inputs.picture),
            TextureView(inputs.sky),
            Sampler(inputs.sampler),
            TextureView(inputs.tables[0]),
            TextureView(inputs.tables[1]),
            Sampler(inputs.table_sampler),
            TextureView(inputs.tables[2]),
        ];
        let entries: Vec<_> = (0..)
            .zip(bindings)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Sky Maps"),
            layout: &self.layout,
            entries: &entries,
        })
    }

    /// Draws the six faces of a level. The faces are the instances `first` to `first + 5`,
    /// which the shader reads as the face and, divided by six, as the level.
    pub fn draw_cube(
        &self,
        encoder: &mut CommandEncoder,
        pipeline: &RenderPipeline,
        (target, level): (&CubeMap, u32),
        (group, first): (&BindGroup, u32),
    ) {
        for face in 0..6 {
            let view = target.texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2),
                base_mip_level: level,
                mip_level_count: Some(1),
                base_array_layer: face,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let slot = first + face;
            self.draw(encoder, pipeline, &view, group, slot..slot + 1);
        }
    }

    /// Draws into one view: a face, or a table.
    pub fn draw(
        &self,
        encoder: &mut CommandEncoder,
        pipeline: &RenderPipeline,
        view: &TextureView,
        group: &BindGroup,
        instances: Range<u32>,
    ) {
        draw_into(encoder, pipeline, view, group, instances);
    }
}

/// Draws the triangle of `vs_main` of `cube_filter.wgsl` into one view with the bindings of
/// group 0, as the instances `instances`: the shader reads each as a face and a level.
pub(crate) fn draw_into(
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    view: &TextureView,
    group: &BindGroup,
    instances: Range<u32>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Sky Maps"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw_counted(0..3, instances);
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let texture = |view_dimension| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let types = [
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        texture(TextureViewDimension::D2),
        texture(TextureViewDimension::Cube),
        sampler,
        texture(TextureViewDimension::D2),
        texture(TextureViewDimension::D2),
        sampler,
        texture(TextureViewDimension::D2),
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
        label: Some("Sky Maps"),
        entries: &entries,
    })
}
