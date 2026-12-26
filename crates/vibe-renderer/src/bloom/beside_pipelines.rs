//! What draws the small picture of [`Beside`](super::beside::Beside).

use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, BufferBindingType, CompareFunction, Device,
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
    /// The group 0 of what hides, which does not read the depth that it draws.
    hide_layout: BindGroupLayout,
    material_layout: BindGroupLayout,
    /// For materials without textures. Made for the first picture.
    untextured: Option<BindGroup>,
    glow: Sides,
    /// For bodies that another small one may hide.
    glow_behind: Sides,
    hide: Sides,
    hide_masked: Sides,
}

impl BesidePipelines {
    pub fn new(device: &Device) -> Self {
        let (layout, hide_layout) = (create_layout(device, true), create_layout(device, false));
        let material_layout =
            create_material_texture_bind_group_layout(device, "Glow Beside Material Layout");
        let objects_layout = create_objects_layout(device);
        let pipeline_layout = |first| {
            let groups = [first, &objects_layout, &material_layout].map(Some);
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Glow Beside Pipeline Layout"),
                bind_group_layouts: &groups,
                immediate_size: 0,
            })
        };
        let layouts = [&layout, &hide_layout].map(pipeline_layout);
        let source = [shader_file!("fog.wgsl"), shader_file!("glow_beside.wgsl")].join("\n");
        let module = shader::create_material_shader(device, &source, "Glow Beside Shader");
        let sides = |vertex, fragment| {
            let entries = (vertex, fragment);
            let layout = &layouts[usize::from(vertex == "vs_hide")];
            [false, true].map(|both| create_pipeline(device, (layout, &module), entries, both))
        };
        Self {
            glow: sides("vs_glow", Some("fs_glow")),
            glow_behind: sides("vs_glow", Some("fs_glow_behind")),
            hide: sides("vs_hide", None),
            hide_masked: sides("vs_hide", Some("fs_hide_masked")),
            layout,
            hide_layout,
            material_layout,
            untextured: None,
        }
    }

    /// The pipeline for a body that glows. `behind` is whether another small one may hide it.
    pub fn glow(&self, object: &DrawObject, behind: bool) -> &RenderPipeline {
        let sides = if behind {
            &self.glow_behind
        } else {
            &self.glow
        };
        &sides[usize::from(object.double_sided)]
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

    /// The group 0 of the bodies that glow, with what they read in the order of the bindings, or
    /// of those that hide, which read only the first.
    pub fn bind_group(&self, groups: &mut KeptBindGroups, read: &[BindingResource]) -> BindGroup {
        let layout = if read.len() == 1 {
            &self.hide_layout
        } else {
            &self.layout
        };
        let mut binding = 0..;
        let entries = read.iter().map(|resource| wgpu::BindGroupEntry {
            binding: binding.next().expect("a range without an end"),
            resource: resource.clone(),
        });
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Glow Beside Bind Group"),
            layout,
            entries: &entries.collect::<Vec<_>>(),
        })
    }
}

/// The group 0 of the bodies that glow, or of those that hide.
fn create_layout(device: &Device, glows: bool) -> BindGroupLayout {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    let buffer = |binding, ty| {
        let ty = wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        entry(binding, ShaderStages::VERTEX_FRAGMENT, ty)
    };
    let hiding = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Depth,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: true,
    };
    let entries = [
        buffer(0, BufferBindingType::Uniform),
        buffer(1, BufferBindingType::Uniform),
        buffer(2, BufferBindingType::Storage { read_only: true }),
        buffer(3, BufferBindingType::Uniform),
        buffer(4, BufferBindingType::Uniform),
        entry(5, ShaderStages::FRAGMENT, hiding),
        entry(6, ShaderStages::FRAGMENT, hiding),
    ];
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Glow Beside Bind Group Layout"),
        entries: if glows { &entries } else { &entries[..1] },
    })
}

/// The most of two lights. What hides a body is in the depths that were drawn before, so of two that
/// reach the same pixel here, none is behind the other: one of them is drawn wider than it is.
const MOST: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One,
    dst_factor: wgpu::BlendFactor::One,
    operation: wgpu::BlendOperation::Max,
};

/// A pipeline that draws the light of bodies (`vs_glow`), or only their depth.
fn create_pipeline(
    device: &Device,
    (layout, module): (&PipelineLayout, &ShaderModule),
    (vertex, fragment): (&str, Option<&str>),
    double_sided: bool,
) -> RenderPipeline {
    let light = [Some(wgpu::ColorTargetState {
        format: TextureFormat::Rgba16Float,
        blend: Some(wgpu::BlendState {
            color: MOST,
            alpha: MOST,
        }),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    let glows = vertex == "vs_glow";
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Glow Beside Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            buffers: &[Some(Vertex::desc())],
            compilation_options: Default::default(),
        },
        fragment: fragment.map(|entry_point| wgpu::FragmentState {
            module,
            entry_point: Some(entry_point),
            targets: if glows { &light } else { &[] },
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: (!double_sided).then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(!glows),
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
