//! What draws the small picture of [`Beside`](super::beside::Beside).

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferBindingType, ColorWrites, CompareFunction, Device,
    PipelineLayout, Queue, RenderPipeline, ShaderModule, ShaderStages, TextureFormat,
};

use crate::objects::{create_objects_layout, DrawObject, SurfaceKind};
use crate::pass::KeptBindGroups;
use crate::pbr::{create_material_texture_bind_group, create_material_texture_bind_group_layout};
use crate::shader;
use crate::texture_utils::DefaultTextures;
use crate::vertex::Vertex;
use crate::work::CountedDevice;

/// Samples of a pixel, for a light that covers only a part of it.
pub(super) const SAMPLES: u32 = 4;

/// A pipeline for surfaces with one visible side, and one for those with two.
type Sides = [RenderPipeline; 2];

pub(super) struct BesidePipelines {
    layout: BindGroupLayout,
    material_layout: BindGroupLayout,
    /// For materials without textures. Made for the first picture.
    untextured: Option<BindGroup>,
    glow: Sides,
    hide: Sides,
    hide_masked: Sides,
}

impl BesidePipelines {
    pub fn new(device: &Device) -> Self {
        let layout = create_layout(device);
        let material_layout =
            create_material_texture_bind_group_layout(device, "Glow Beside Material Layout");
        let objects_layout = create_objects_layout(device);
        let groups = [&layout, &objects_layout, &material_layout].map(Some);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Glow Beside Pipeline Layout"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        let source = [shader_file!("fog.wgsl"), shader_file!("glow_beside.wgsl")].join("\n");
        let module = shader::create_material_shader(device, &source, "Glow Beside Shader");
        let sides = |entries, writes| {
            [false, true].map(|both| {
                create_pipeline(device, (&pipeline_layout, &module), entries, writes, both)
            })
        };
        Self {
            glow: sides(("vs_glow", "fs_glow"), ColorWrites::ALL),
            hide: sides(("vs_hide", "fs_hide"), ColorWrites::empty()),
            hide_masked: sides(("vs_hide", "fs_hide_masked"), ColorWrites::empty()),
            layout,
            material_layout,
            untextured: None,
        }
    }

    /// The pipeline for a body that glows.
    pub fn glow(&self, object: &DrawObject) -> &RenderPipeline {
        &self.glow[usize::from(object.double_sided)]
    }

    /// The pipeline for a body that only hides others.
    pub fn hide(&self, object: &DrawObject) -> &RenderPipeline {
        let sides = if object.kind == SurfaceKind::Masked {
            &self.hide_masked
        } else {
            &self.hide
        };
        &sides[usize::from(object.double_sided)]
    }

    /// Makes what stands for the textures of a material without any.
    pub fn need_untextured(&mut self, device: &Device, queue: &Queue) {
        if self.untextured.is_none() {
            self.untextured = Some(create_material_texture_bind_group(
                device,
                &self.material_layout,
                &DefaultTextures::new(device, queue).material_views(),
                "Glow Beside Default Material Bind Group",
            ));
        }
    }

    pub fn untextured(&self) -> Option<&BindGroup> {
        self.untextured.as_ref()
    }

    /// The group 0 of the shader, with its buffers in the order of their bindings.
    pub fn bind_group(&self, groups: &mut KeptBindGroups, buffers: [&Buffer; 5]) -> BindGroup {
        let mut binding = 0..;
        let entries = buffers.map(|buffer| wgpu::BindGroupEntry {
            binding: binding.next().expect("a range without an end"),
            resource: buffer.as_entire_binding(),
        });
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Glow Beside Bind Group"),
            layout: &self.layout,
            entries: &entries,
        })
    }
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Glow Beside Bind Group Layout"),
        entries: &[
            entry(0, BufferBindingType::Uniform),
            entry(1, BufferBindingType::Uniform),
            entry(2, BufferBindingType::Storage { read_only: true }),
            entry(3, BufferBindingType::Uniform),
            entry(4, BufferBindingType::Uniform),
        ],
    })
}

fn create_pipeline(
    device: &Device,
    (layout, module): (&PipelineLayout, &ShaderModule),
    (vertex, fragment): (&str, &str),
    write_mask: ColorWrites,
    double_sided: bool,
) -> RenderPipeline {
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Glow Beside Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            buffers: &[Some(Vertex::desc())],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &[Some(wgpu::ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: None,
                write_mask,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: (!double_sided).then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: SAMPLES,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}
