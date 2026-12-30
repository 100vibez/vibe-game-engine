//! Draws the visible water: the mirrored picture over its own colour, which the scene lights.
use super::pass::{entry, missing};
use super::seen::BoxOfWater;
use super::wind::{STEEPEST_WAVES, WIDEST_TILT};
use super::WaterParts;
use crate::objects::{DrawObject, ObjectTable};
use crate::pass::{surface_groups, NodeContext, NodeError, PassResources};
use crate::pass::{SurfaceLayouts, SurfaceSamplers};
use crate::pbr::{PbrPipeline, SurfaceEntry};
use crate::timing::TimedEncoder;
use crate::vertex::Vertex;
use crate::work::{CountedDevice, CountedPass};
use crate::WaterWaves;
use crate::HDR_FORMAT;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, BlendState, Buffer, BufferBindingType,
    Color, ColorTargetState, ColorWrites, CompareFunction, DepthBiasState, DepthStencilState,
    Device, FilterMode, FragmentState, IndexFormat, LoadOp, Operations, PipelineCompilationOptions,
    PipelineLayoutDescriptor, RenderPassColorAttachment, RenderPassDepthStencilAttachment,
    RenderPassDescriptor, RenderPipeline, RenderPipelineDescriptor, Sampler, SamplerBindingType,
    SamplerDescriptor, ShaderStages, StoreOp, TextureFormat, TextureSampleType, TextureView,
    TextureViewDimension, VertexState,
};

/// The mirrored view with its depth, and the copy of the picture that has the bed, if the water
/// reads one.
type Pictures<'a> = (&'a [TextureView; 2], Option<&'a TextureView>);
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
    pub fn new(device: &Device, depth: TextureFormat, parts: WaterParts) -> Self {
        let surfaces = PbrPipeline::new(device, HDR_FORMAT, Some(depth), parts.shader);
        let layout = water_layout(device, parts.copies_bed);
        let pipe = pipeline(device, depth, (&surfaces, &layout), parts);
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
        (capture, behind): Pictures<'_>,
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
        // Nothing reads the last one without a map.
        let map = map_of(r).unwrap_or(&capture[0]);
        let mut entries = vec![
            entry(0, view.as_entire_binding()),
            entry(1, table.model_buffer().as_entire_binding()),
            entry(2, BindingResource::Sampler(sampler)),
            entry(3, BindingResource::TextureView(&capture[0])),
            entry(4, BindingResource::TextureView(&capture[1])),
            entry(5, BindingResource::TextureView(map)),
        ];
        if let Some(behind) = behind {
            // The pass only reads the depth that it is drawn against, so it needs no copy.
            let depth = r.targets.depth.as_deref().ok_or_else(|| missing("depth"))?;
            entries.push(entry(6, BindingResource::TextureView(behind)));
            entries.push(entry(7, BindingResource::TextureView(depth)));
        }
        let water = ctx.bind_groups.get(&BindGroupDescriptor {
            label: Some("Level water surface"),
            layout: &self.layout,
            entries: &entries,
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
        pictures: Pictures<'_>,
        marks: Option<&TextureView>,
        question: Option<&BoxOfWater<'_>>,
    ) -> Result<(), NodeError> {
        let hdr = r.targets.hdr.as_deref().ok_or_else(|| missing("HDR"))?;
        let depth = r.targets.depth.as_deref().ok_or_else(|| missing("depth"))?;
        let groups = self.groups(ctx, r, table, view, pictures)?;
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
            occlusion_query_set: question.map(BoxOfWater::answers),
            ..Default::default()
        });
        if let Some(question) = question {
            question.draw(&mut pass);
        }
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

/// The picture with the depth of the water, once it is there.
fn map_of(r: &PassResources) -> Option<&TextureView> {
    r.water.as_ref()?.depth.as_ref()?.map.as_ref()
}

/// What the shader is made with: whether there is a mirrored view, and the waves of a wind.
fn constants_of(mirrors: bool, waves: Option<WaterWaves>) -> [(&'static str, f64); 5] {
    let mirrors = f64::from(u8::from(mirrors));
    let (waves, looks) = waves.map_or((0, 1), |w| (w.count(), w.looks()));
    [
        ("mirrors_view", mirrors),
        ("wave_count", waves as f64),
        ("tilts", looks as f64),
        ("steepest_waves", f64::from(STEEPEST_WAVES)),
        ("widest_tilt", f64::from(WIDEST_TILT)),
    ]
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

/// Group 2: the mirrored view, the table of objects, what that view has seen, the depth of the
/// water, and with `copies_bed` the picture and the depth of what is behind the water.
fn water_layout(device: &Device, copies_bed: bool) -> BindGroupLayout {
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
    let mut types = vec![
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
        (
            ShaderStages::FRAGMENT,
            picture(TextureSampleType::Float { filterable: true }),
        ),
    ];
    if copies_bed {
        let light = picture(TextureSampleType::Float { filterable: true });
        types.push((ShaderStages::FRAGMENT, light));
        types.push((ShaderStages::FRAGMENT, picture(TextureSampleType::Depth)));
    }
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

/// The lit picture, and the marks for the reflections on the screen.
fn drawn_into(parts: WaterParts) -> Vec<Option<ColorTargetState>> {
    let lit = ColorTargetState {
        format: HDR_FORMAT,
        blend: (parts.has_depth && !parts.copies_bed)
            .then_some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: ColorWrites::ALL,
    };
    let marks = parts.hides_rays.then(|| MARKS_FORMAT.into());
    std::iter::once(lit).chain(marks).map(Some).collect()
}

fn pipeline(
    device: &Device,
    depth: TextureFormat,
    (surfaces, water): (&PbrPipeline, &BindGroupLayout),
    parts: WaterParts,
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
    let entry_point = match (parts.has_depth, parts.copies_bed, parts.hides_rays) {
        (false, _, false) => "water_pixel",
        (false, _, true) => "water_pixel_marked",
        (true, false, false) => "water_over_bed",
        (true, false, true) => "water_over_bed_marked",
        (true, true, false) => "water_with_bed",
        (true, true, true) => "water_with_bed_marked",
    };
    let targets = drawn_into(parts);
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
            compilation_options: PipelineCompilationOptions {
                constants: &constants_of(parts.mirrored.is_some(), parts.waves),
                ..Default::default()
            },
        }),
        primitive: Default::default(),
        depth_stencil: Some(before_the_ground(depth)),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline_config::QualityTier;

    // REQ-RND-164, criterion 9 and the table of the levels
    #[test]
    fn req_rnd_164_the_shader_has_the_waves_and_looks_of_each_level() {
        for (tier, waves, looks) in [
            (QualityTier::Low, 4., 6.),
            (QualityTier::Medium, 8., 8.),
            (QualityTier::High, 12., 10.),
            (QualityTier::Ultra, 16., 16.),
        ] {
            let constants = constants_of(true, Some(WaterWaves::of(tier)));
            assert_eq!(constants[0], ("mirrors_view", 1.), "{tier:?}");
            assert_eq!(constants[1], ("wave_count", waves), "{tier:?}");
            assert_eq!(constants[2], ("tilts", looks), "{tier:?}");
        }
        assert_eq!(constants_of(false, None)[1], ("wave_count", 0.));
    }
}
