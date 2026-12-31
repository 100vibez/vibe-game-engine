//! The pipelines of the G-buffer pass.

use std::sync::OnceLock;

use wgpu::{
    BindGroup, BindGroupLayout, ColorTargetState, Device, Queue, RenderPipeline, TextureFormat,
};

use super::{SurfaceParts, BASE_COLOR_FORMAT, EMISSIVE_FORMAT, NORMALS_FORMAT, ROUGHNESS_FORMAT};
use crate::ground_layers::ground_layout;
use crate::objects::{create_objects_layout, DrawObject, Drawing, ObjectPipelines, ObjectShaders};
use crate::pass::kept_bind_groups::KeptBindGroups;
use crate::pbr::{create_material_texture_bind_group, create_material_texture_bind_group_layout};
use crate::slots::GroundLayerSettings;
use crate::texture_utils::DefaultTextures;
use crate::vertex::Vertex;
use crate::{shader, work::CountedDevice};

pub(super) struct GBufferPipeline {
    pipelines: ObjectPipelines,
    /// Made with the first level water.
    water: OnceLock<ObjectPipelines>,
    /// For materials with layers of ground, by whether both sides are seen and whether repeats are
    /// hidden. Made with the first such object.
    layered: [OnceLock<RenderPipeline>; 4],
    source: Source,
    camera_bind_group_layout: BindGroupLayout,
    /// For materials without textures.
    pub untextured: BindGroup,
}

impl GBufferPipeline {
    pub fn new(
        device: &Device,
        queue: &Queue,
        depth_format: TextureFormat,
        parts: SurfaceParts,
    ) -> Self {
        let camera_bind_group_layout = camera_layout(device);
        let objects_layout = create_objects_layout(device);

        // Same layout as the opaque pass, so both use the same bind groups.
        let material_bind_group_layout =
            create_material_texture_bind_group_layout(device, "GBuffer Material Bind Group Layout");

        let layouts = pipeline_layouts(
            device,
            [
                &camera_bind_group_layout,
                &objects_layout,
                &material_bind_group_layout,
            ],
        );

        // Deferred lighting needs two more pictures.
        let formats = [
            NORMALS_FORMAT,
            ROUGHNESS_FORMAT,
            BASE_COLOR_FORMAT,
            EMISSIVE_FORMAT,
        ];
        let targets: Vec<_> = formats
            .into_iter()
            .take(if parts.deferred { 4 } else { 2 })
            .map(|format| Some(ColorTargetState::from(format)))
            .collect();
        let source = Source {
            shaders: Default::default(),
            layouts,
            targets,
            depth_format,
            parts,
        };

        let textures = DefaultTextures::new(device, queue);
        Self {
            pipelines: ObjectPipelines::new(|drawing| {
                source.create(device, (drawing, false), "fs_main")
            }),
            water: OnceLock::new(),
            layered: Default::default(),
            source,
            camera_bind_group_layout,
            untextured: create_material_texture_bind_group(
                device,
                &material_bind_group_layout,
                &textures.material_views(),
                "GBuffer Default Material Bind Group",
            ),
        }
    }

    /// The pipeline for an object.
    pub fn choose(&self, device: &Device, object: &DrawObject) -> &RenderPipeline {
        if self.source.parts.ground.is_some() && object.ground.is_some() {
            let drawing = Drawing {
                double_sided: object.double_sided,
                hides_repeats: object.hides_repeats,
            };
            let index = usize::from(drawing.double_sided) + 2 * usize::from(drawing.hides_repeats);
            return self.layered[index]
                .get_or_init(|| self.source.create(device, (drawing, true), "fs_main"));
        }
        self.pipelines.choose(object, |drawing| {
            self.source.create(device, (drawing, false), "fs_main")
        })
    }

    /// The pipeline for a piece of level water, which is marked so that its own pass lights it.
    pub fn choose_water(&self, device: &Device, object: &DrawObject) -> &RenderPipeline {
        let make = |drawing| self.source.create(device, (drawing, false), "fs_water");
        let water = self.water.get_or_init(|| ObjectPipelines::new(make));
        water.choose(object, make)
    }

    pub fn camera_bind_group(
        &self,
        groups: &mut KeptBindGroups,
        buffer: &wgpu::Buffer,
    ) -> BindGroup {
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("GBuffer Camera Bind Group"),
            layout: &self.camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }
}

fn camera_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("GBuffer Camera Bind Group Layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// The shader of the pass, for objects that hide the repeats of their maps or for others, and
/// for a frame that is lit afterwards or not, with clear coats or without (ADR-0223).
/// `has_layers` is for materials with layers of ground (REQ-RND-167).
fn source((hides_repeats, has_layers): (bool, bool), (deferred, coats): (bool, bool)) -> String {
    [
        shader::material_reads(hides_repeats),
        shader::gbuffer(deferred, coats, has_layers).into(),
    ]
    .concat()
}

/// What all pipelines of the pass have in common.
struct Source {
    /// For materials without layers of ground and with them, as the layouts.
    shaders: [ObjectShaders; 2],
    layouts: [wgpu::PipelineLayout; 2],
    targets: Vec<Option<ColorTargetState>>,
    depth_format: TextureFormat,
    parts: SurfaceParts,
}

/// The layouts for a material without layers of ground and with them.
fn pipeline_layouts(device: &Device, groups: [&BindGroupLayout; 3]) -> [wgpu::PipelineLayout; 2] {
    let ground = ground_layout(device);
    let all = [groups[0], groups[1], groups[2], &ground].map(Some);
    let layout = |label, groups| {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: groups,
            immediate_size: 0,
        })
    };
    [
        layout("GBuffer Pipeline Layout", &all[..3]),
        layout("GBuffer Ground Pipeline Layout", &all),
    ]
}

impl Source {
    /// The shader for a drawing, for a material with layers of ground or not.
    fn shader(
        &self,
        device: &Device,
        (drawing, has_layers): (Drawing, bool),
    ) -> &wgpu::ShaderModule {
        let frame = (self.parts.deferred, self.parts.coats);
        self.shaders[usize::from(has_layers)].get(drawing, || {
            shader::create_material_shader(
                device,
                &source((drawing.hides_repeats, has_layers), frame),
                "GBuffer",
            )
        })
    }

    /// The pipeline whose pixels come from `entry`, for a material with layers of ground or not.
    fn create(
        &self,
        device: &Device,
        (drawing, has_layers): (Drawing, bool),
        entry: &str,
    ) -> RenderPipeline {
        let which = usize::from(has_layers);
        let ground = self.parts.ground.filter(|_| has_layers);
        let ground = ground.map(GroundLayerSettings::constants);
        let constants = ground.as_ref().map_or(&[][..], |both| &both[..]);
        let shader = self.shader(device, (drawing, has_layers));
        device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("GBuffer Pipeline"),
            layout: Some(&self.layouts[which]),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                buffers: &Vertex::with_second_coordinates(),
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(entry),
                targets: &self.targets,
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants,
                    ..Default::default()
                },
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: (!drawing.double_sided).then_some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: self.depth_format,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use wgpu::naga::{front::wgsl, valid};

    // Without a GPU, as the pass puts the shaders together.
    #[test]
    fn req_rnd_085_both_shaders_of_the_pass_are_valid() {
        let frames = [(false, false), (true, false), (false, true), (true, true)];
        let reads = [(false, false), (true, false), (false, true), (true, true)];
        let all = reads.map(|reads| frames.map(|frame| (reads, frame)));
        for (reads, frame) in all.into_iter().flatten() {
            let source = super::source(reads, frame);
            let source = super::shader::material_shader_source(&source);
            let module = wgsl::parse_str(&source)
                .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
            let mut validator = valid::Validator::new(Default::default(), Default::default());
            let checked = validator.validate(&module);
            assert!(checked.is_ok(), "{reads:?} {frame:?}: {checked:?}");
        }
    }
}
