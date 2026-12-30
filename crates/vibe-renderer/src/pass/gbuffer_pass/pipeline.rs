//! The pipelines of the G-buffer pass.

use std::sync::OnceLock;

use wgpu::{
    BindGroup, BindGroupLayout, ColorTargetState, Device, Queue, RenderPipeline, TextureFormat,
};

use super::{BASE_COLOR_FORMAT, EMISSIVE_FORMAT, NORMALS_FORMAT, ROUGHNESS_FORMAT};
use crate::objects::{create_objects_layout, DrawObject, Drawing, ObjectPipelines, ObjectShaders};
use crate::pass::kept_bind_groups::KeptBindGroups;
use crate::pbr::{create_material_texture_bind_group, create_material_texture_bind_group_layout};
use crate::texture_utils::DefaultTextures;
use crate::vertex::Vertex;
use crate::{shader, work::CountedDevice};

pub(super) struct GBufferPipeline {
    pipelines: ObjectPipelines,
    /// Made with the first level water.
    water: OnceLock<ObjectPipelines>,
    source: Source,
    camera_bind_group_layout: BindGroupLayout,
    /// For the ground from a grid of heights, made when a frame first has one.
    terrain: std::sync::OnceLock<RenderPipeline>,
    /// For materials without textures.
    pub untextured: BindGroup,
}

impl GBufferPipeline {
    pub fn new(
        device: &Device,
        queue: &Queue,
        depth_format: TextureFormat,
        (deferred, coats): (bool, bool),
    ) -> Self {
        let camera_bind_group_layout = camera_layout(device);
        let objects_layout = create_objects_layout(device);

        // Same layout as the opaque pass, so both use the same bind groups.
        let material_bind_group_layout =
            create_material_texture_bind_group_layout(device, "GBuffer Material Bind Group Layout");

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("GBuffer Pipeline Layout"),
            bind_group_layouts: &[
                Some(&camera_bind_group_layout),
                Some(&objects_layout),
                Some(&material_bind_group_layout),
            ],
            immediate_size: 0,
        });

        // Deferred lighting needs two more pictures.
        let formats = [
            NORMALS_FORMAT,
            ROUGHNESS_FORMAT,
            BASE_COLOR_FORMAT,
            EMISSIVE_FORMAT,
        ];
        let targets: Vec<_> = formats
            .into_iter()
            .take(if deferred { 4 } else { 2 })
            .map(|format| Some(ColorTargetState::from(format)))
            .collect();
        let source = Source {
            shaders: ObjectShaders::default(),
            layout: pipeline_layout,
            targets,
            depth_format,
            coats: (deferred, coats),
        };

        let textures = DefaultTextures::new(device, queue);
        Self {
            pipelines: ObjectPipelines::new(|drawing| source.create(device, drawing, "fs_main")),
            water: OnceLock::new(),
            source,
            camera_bind_group_layout,
            terrain: std::sync::OnceLock::new(),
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
        self.pipelines.choose(object, |drawing| {
            self.source.create(device, drawing, "fs_main")
        })
    }

    /// The pipeline for a piece of level water, which is marked so that its own pass lights it.
    pub fn choose_water(&self, device: &Device, object: &DrawObject) -> &RenderPipeline {
        let make = |drawing| self.source.create(device, drawing, "fs_water");
        let water = self.water.get_or_init(|| ObjectPipelines::new(make));
        water.choose(object, make)
    }

    /// The pipeline for the ground from a grid of heights (REQ-RND-161).
    pub fn terrain(&self, device: &Device) -> &RenderPipeline {
        self.terrain.get_or_init(|| {
            crate::terrain::gbuffer_pipeline(
                device,
                &self.camera_bind_group_layout,
                &self.source.targets,
                self.source.depth_format,
                self.source.coats,
            )
        })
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
fn source(hides_repeats: bool, (deferred, coats): (bool, bool)) -> String {
    [
        shader::material_reads(hides_repeats),
        shader::gbuffer(deferred, coats).into(),
    ]
    .concat()
}

/// What all pipelines of the pass have in common.
struct Source {
    shaders: ObjectShaders,
    layout: wgpu::PipelineLayout,
    targets: Vec<Option<ColorTargetState>>,
    depth_format: TextureFormat,
    /// Whether surfaces are lit afterwards, and whether some have clear coats.
    coats: (bool, bool),
}

impl Source {
    /// The pipeline whose pixels come from `entry`.
    fn create(&self, device: &Device, drawing: Drawing, entry: &str) -> RenderPipeline {
        let shader = self.shaders.get(drawing, || {
            shader::create_material_shader(
                device,
                &source(drawing.hides_repeats, self.coats),
                "GBuffer",
            )
        });
        device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("GBuffer Pipeline"),
            layout: Some(&self.layout),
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
                compilation_options: Default::default(),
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
        let all = [false, true].map(|hides_repeats| frames.map(|frame| (hides_repeats, frame)));
        for (hides_repeats, frame) in all.into_iter().flatten() {
            let source = super::source(hides_repeats, frame);
            let source = super::shader::material_shader_source(&source);
            let module = wgsl::parse_str(&source)
                .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
            let mut validator = valid::Validator::new(Default::default(), Default::default());
            let checked = validator.validate(&module);
            assert!(checked.is_ok(), "{hides_repeats} {frame:?}: {checked:?}");
        }
    }
}
