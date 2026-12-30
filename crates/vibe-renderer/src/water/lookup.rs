//! Draws the visible water: the mirrored picture over its own colour, which the scene lights.
use super::pass::{entry, missing};
use crate::objects::{DrawObject, ObjectTable};
use crate::pass::{surface_groups, NodeContext, NodeError, PassResources};
use crate::pass::{SurfaceLayouts, SurfaceSamplers};
use crate::pbr::{PbrPipeline, SurfaceEntry, SurfaceShader};
use crate::timing::TimedEncoder;
use crate::vertex::Vertex;
use crate::work::{CountedDevice, CountedPass};
use crate::HDR_FORMAT;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, Buffer, BufferBindingType, Color,
    CompareFunction, DepthBiasState, DepthStencilState, Device, FilterMode, FragmentState,
    IndexFormat, LoadOp, Operations, PipelineLayoutDescriptor, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
    StoreOp, TextureFormat, TextureSampleType, TextureView, TextureViewDimension, VertexState,
};

/// The picture that marks the pixels of the water, for the reflections on the screen.
pub(crate) const MARKS_FORMAT: TextureFormat = TextureFormat::R8Unorm;

pub(super) struct Lookup {
    /// The layouts of the groups that all lit surfaces have. It makes no pipeline of its own.
    surfaces: PbrPipeline,
    layout: BindGroupLayout,
    pipe: RenderPipeline,
    shadow_sampler: Sampler,
}

impl Lookup {
    /// With `marks` it also draws into a picture of the marks.
    pub fn new(device: &Device, depth: TextureFormat, shader: SurfaceShader, marks: bool) -> Self {
        let surfaces = PbrPipeline::new(device, HDR_FORMAT, Some(depth), shader);
        let layout = water_layout(device);
        let pipe = pipeline(device, depth, (&surfaces, &layout), marks);
        let shadow_sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("Level water shadows"),
            compare: Some(CompareFunction::LessEqual),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        Self {
            surfaces,
            layout,
            pipe,
            shadow_sampler,
        }
    }

    /// The bind groups of a frame, each with its number.
    fn groups(
        &self,
        ctx: &mut NodeContext<'_>,
        r: &PassResources,
        table: &ObjectTable,
        (view, sampler): (&Buffer, &Sampler),
        capture: &[TextureView; 2],
    ) -> Result<[(u32, BindGroup); 6], NodeError> {
        let surfaces = &self.surfaces;
        let layouts = SurfaceLayouts {
            shadows: &surfaces.shadow_bind_group_layout,
            effects: &surfaces.fog_bind_group_layout,
        };
        let samplers = SurfaceSamplers {
            shadow: &self.shadow_sampler,
            probes: sampler,
        };
        let [shadows, effects] =
            surface_groups(ctx.bind_groups, surfaces.shader(), &layouts, &samplers, r)?;
        let water = ctx.bind_groups.get(&BindGroupDescriptor {
            label: Some("Level water surface"),
            layout: &self.layout,
            entries: &[
                entry(0, view.as_entire_binding()),
                entry(1, table.model_buffer().as_entire_binding()),
                entry(2, BindingResource::Sampler(sampler)),
                entry(3, BindingResource::TextureView(&capture[0])),
                entry(4, BindingResource::TextureView(&capture[1])),
            ],
        });
        let sky = r.ibl_bind_group().ok_or_else(|| missing("sky"))?;
        let camera = &r.view()?.camera;
        let light = r.light_buffers()?;
        Ok([
            (0, surfaces.camera_bind_group(ctx.bind_groups, camera)),
            (1, surfaces.lighting_bind_group(ctx.bind_groups, &light)),
            (2, water),
            (3, shadows),
            (5, BindGroup::clone(sky)),
            (6, effects),
        ])
    }

    pub fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        r: &PassResources,
        (table, pieces): (&ObjectTable, &[&DrawObject]),
        view: (&Buffer, &Sampler),
        (capture, marks): (&[TextureView; 2], Option<&TextureView>),
    ) -> Result<(), NodeError> {
        let hdr = r.targets.hdr.as_deref().ok_or_else(|| missing("HDR"))?;
        let depth = r.targets.depth.as_deref().ok_or_else(|| missing("depth"))?;
        let groups = self.groups(ctx, r, table, view, capture)?;
        let lit = Some(drawn_over(hdr, LoadOp::Load));
        let marks = marks.map(|marks| Some(drawn_over(marks, LoadOp::Clear(Color::BLACK))));
        let colors: Vec<_> = std::iter::once(lit).chain(marks).collect();
        let mut pass = ctx.encoder.start_render_pass(&RenderPassDescriptor {
            label: Some("Level water surface"),
            color_attachments: &colors,
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipe);
        for (index, group) in &groups {
            pass.set_bind_group(*index, group, &[]);
        }
        for o in pieces {
            pass.set_vertex_buffer(0, o.vertex_buffer.slice(..));
            pass.set_index_buffer(o.index_buffer.slice(..), IndexFormat::Uint32);
            pass.draw_indexed_counted(o.indices.clone(), 0, o.row..o.row + 1);
        }
        Ok(())
    }
}

/// A picture that the water is drawn into.
fn drawn_over(view: &TextureView, load: LoadOp<Color>) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load,
            store: StoreOp::Store,
        },
    }
}

/// Group 2: the mirrored view, the table of objects, and what that view has seen.
fn water_layout(device: &Device) -> BindGroupLayout {
    let buffer = |ty| BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let picture = |sample_type| BindingType::Texture {
        sample_type,
        view_dimension: TextureViewDimension::D2,
        multisampled: false,
    };
    let types = [
        (ShaderStages::FRAGMENT, buffer(BufferBindingType::Uniform)),
        (
            ShaderStages::VERTEX,
            buffer(BufferBindingType::Storage { read_only: true }),
        ),
        (
            ShaderStages::FRAGMENT,
            BindingType::Sampler(SamplerBindingType::Filtering),
        ),
        (
            ShaderStages::FRAGMENT,
            picture(TextureSampleType::Float { filterable: true }),
        ),
        (ShaderStages::FRAGMENT, picture(TextureSampleType::Depth)),
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, (visibility, ty))| BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("Level water surface"),
        entries: &entries,
    })
}

/// The water is drawn where nothing stands before it, also on its own depth.
fn before_the_ground(format: TextureFormat) -> DepthStencilState {
    DepthStencilState {
        format,
        depth_write_enabled: Some(false),
        depth_compare: Some(CompareFunction::LessEqual),
        stencil: Default::default(),
        bias: DepthBiasState {
            constant: -2,
            ..Default::default()
        },
    }
}

fn pipeline(
    device: &Device,
    depth: TextureFormat,
    (surfaces, water): (&PbrPipeline, &BindGroupLayout),
    marks: bool,
) -> RenderPipeline {
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("Level water lookup"),
        bind_group_layouts: &[
            Some(&surfaces.camera_bind_group_layout),
            Some(&surfaces.lighting_bind_group_layout),
            Some(water),
            Some(&surfaces.shadow_bind_group_layout),
            None,
            Some(&surfaces.skybox_bind_group_layout),
            Some(&surfaces.fog_bind_group_layout),
        ],
        immediate_size: 0,
    });
    let source = surfaces.shader().source(SurfaceEntry::LevelWater);
    let module = crate::shader::create_shader_module(device, &source, "Level water");
    let lit = Some(HDR_FORMAT.into());
    let (entry_point, targets) = if marks {
        let marks = Some(MARKS_FORMAT.into());
        ("water_pixel_marked", vec![lit, marks])
    } else {
        ("water_pixel", vec![lit])
    };
    device.make_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Level water lookup"),
        layout: Some(&layout),
        vertex: VertexState {
            module: &module,
            entry_point: Some("water_vertex"),
            buffers: &[Some(Vertex::desc())],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some(entry_point),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(before_the_ground(depth)),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
