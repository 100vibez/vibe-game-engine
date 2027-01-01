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
pub(super) type Sides = [RenderPipeline; 2];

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
    /// What the pipelines of [`super::beside::over`] are made of.
    pub shader: (PipelineLayout, ShaderModule),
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
        let source = [
            shader_file!("fog.wgsl"),
            shader_file!("glow_beside_seen.wgsl"),
            shader_file!("glow_beside_wide.wgsl"),
            shader_file!("level_change.wgsl"),
            shader_file!("glow_beside.wgsl"),
            shader_file!("clip_of_place.wgsl"),
        ]
        .join("\n");
        let module = shader::create_material_shader(device, &source, "Glow Beside Shader");
        let sides = |vertex, fragment| {
            let entries = (vertex, fragment);
            let glows = vertex == "vs_glow";
            let shader = (&layouts[usize::from(!glows)], &module);
            let light = light_targets(true);
            let targets: &[_] = if glows { &light } else { &[] };
            let depth = if glows { read_depth() } else { write_depth() };
            create_sides(device, shader, entries, (targets, &depth))
        };
        Self {
            glow: sides("vs_glow", Some("fs_glow")),
            glow_behind: sides("vs_glow", Some("fs_glow_behind")),
            hide: sides("vs_hide", None),
            hide_masked: sides("vs_hide", Some("fs_hide_masked")),
            shader: (layouts[0].clone(), module.clone()),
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

    /// The pipeline for a body that only hides others. `is_cut` is whether it may be a level of
    /// detail that comes or goes, which has holes.
    pub fn hide(&self, object: &DrawObject, is_cut: bool) -> &RenderPipeline {
        let sides = if is_cut || object.kind == SurfaceKind::Masked {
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
        let layout = if read.len() == 2 {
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
        entry(6, ShaderStages::VERTEX_FRAGMENT, hiding),
        buffer(7, BufferBindingType::Uniform),
    ];
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Glow Beside Bind Group Layout"),
        entries: if glows { &entries } else { &entries[..2] },
    })
}

/// The most of two lights. What hides a body is in the depths that were drawn before, so of two that
/// reach the same pixel here, none is behind the other: one of them is drawn wider than it is.
const MOST: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One,
    dst_factor: wgpu::BlendFactor::One,
    operation: wgpu::BlendOperation::Max,
};

/// The target of what glows and is not seen through.
fn light_target() -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format: TextureFormat::Rgba16Float,
        blend: Some(wgpu::BlendState {
            color: MOST,
            alpha: MOST,
        }),
        write_mask: wgpu::ColorWrites::ALL,
    }
}

/// The targets of a pass for what is not seen through: its light, and where it was. `has_place` is
/// whether it writes the second.
pub(super) fn light_targets(has_place: bool) -> [Option<wgpu::ColorTargetState>; 2] {
    let mut place = place_target();
    if !has_place {
        place.write_mask = wgpu::ColorWrites::empty();
    }
    [Some(light_target()), Some(place)]
}

/// The target of `place_of_light` in glow_beside_wide.wgsl: the sum of all bodies at a pixel, each
/// by its light.
pub(super) fn place_target() -> wgpu::ColorTargetState {
    let sum = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::ColorTargetState {
        format: TextureFormat::Rgba16Float,
        blend: Some(wgpu::BlendState {
            color: sum,
            alpha: sum,
        }),
        write_mask: wgpu::ColorWrites::ALL,
    }
}

/// The depth of a pass that writes it.
pub(super) fn write_depth() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: TextureFormat::Depth32Float,
        depth_write_enabled: Some(true),
        depth_compare: Some(CompareFunction::LessEqual),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

/// The depth of a pass that only asks it.
pub(super) fn read_depth() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        depth_write_enabled: Some(false),
        ..write_depth()
    }
}

/// The pipelines that draw bodies with these entry points of glow_beside.wgsl.
pub(super) fn create_sides(
    device: &Device,
    (layout, module): (&PipelineLayout, &ShaderModule),
    (vertex, fragment): (&str, Option<&str>),
    (targets, depth): (&[Option<wgpu::ColorTargetState>], &wgpu::DepthStencilState),
) -> Sides {
    [Some(wgpu::Face::Back), None].map(|cull_mode| {
        device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Glow Beside Pipeline"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(vertex),
                buffers: &Vertex::with_second_coordinates(),
                compilation_options: Default::default(),
            },
            fragment: fragment.map(|entry_point| wgpu::FragmentState {
                module,
                entry_point: Some(entry_point),
                targets,
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode,
                ..Default::default()
            },
            depth_stencil: Some(depth.clone()),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        })
    })
}
