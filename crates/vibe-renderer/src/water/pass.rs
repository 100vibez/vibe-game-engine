//! Draw the reflected sky and objects, then shade only the visible triangles of the water.
use super::depth::{DepthOfWater, DepthUniform};
use super::lookup::{Lookup, MARKS_FORMAT};
use super::mirror::{flip, guarded, MirroredDetail, MirroredPart, Sizes};
use super::pipeline::{target, Surface};
use super::seen::Seen;
use super::wind::WindUniform;
use super::WaterParts;
use crate::objects::{ObjectTable, SurfaceKind, Viewer};
use crate::pass::{Node, NodeContext, NodeError, PassResources};
use crate::pbr::CameraUniformPbr;
use crate::place_of_depth::way_from_picture;
use crate::reflection_probes::{begin_capture, Capture};
use crate::work::{CountedDevice, CountedPass, CountedQueue};
use crate::WaterWaves;
use crate::HDR_FORMAT;
use bytemuck::{Pod, Zeroable};
use std::sync::{Arc, Mutex, OnceLock};
use vibe_core::ecs::Entity;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindingResource, Buffer, BufferDescriptor,
    BufferUsages, Color, Device, Extent3d, FilterMode, LoadOp, Queue, Sampler, SamplerDescriptor,
    StoreOp, Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
    TextureView,
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WaterView {
    reflected: [[f32; 4]; 4],
    way_from_mirror: [[f32; 4]; 4],
    wave: [f32; 4],
    depth: DepthUniform,
    wind: WindUniform,
}

struct View {
    water: WaterView,
    surface: CameraUniformPbr,
    sizes: Sizes,
}

impl View {
    /// For a frame with so many `columns` of pixels.
    fn new(
        r: &PassResources,
        height: f32,
        body: &crate::WaterBody,
        (columns, waves): (u32, usize),
    ) -> Self {
        let ripple = body.water.ripples.clamp(0., 2.);
        let time = body.time.unwrap_or_default();
        let depth = body.depth.as_ref().map(DepthOfWater::uniform);
        let wind = body
            .wind
            .as_ref()
            .map(|wind| wind.uniform(waves, f64::from(time), r.camera_position));
        let flip = flip(height);
        let view = r.camera_view * flip;
        let eye = flip.transform_point3(r.camera_position);
        let projection = guarded(&r.camera_projection);
        let reflected = projection * view;
        let water = WaterView {
            reflected: reflected.to_cols_array_2d(),
            way_from_mirror: way_from_picture(view, projection).to_cols_array_2d(),
            wave: [ripple, time, height, 0.],
            depth: depth.unwrap_or_default(),
            wind: wind.unwrap_or_default(),
        };
        let mut surface = CameraUniformPbr::from_matrices(view, projection, eye);
        surface.exposure[1] = height;
        Self {
            water,
            surface,
            sizes: Sizes::new(&view, &projection, columns.div_ceil(2)),
        }
    }
}

pub(crate) struct WaterPass {
    /// What draws the mirrored view, if the water has one, and what is in it.
    capture: Option<(Mutex<Capture>, MirroredDetail)>,
    /// Whether something hides the water, for which nothing need be mirrored.
    seen: Option<Mutex<Seen>>,
    size: [u32; 2],
    waves: usize,
    targets: OnceLock<[TextureView; 2]>,
    /// The copy of the picture that has the bed, if the water reads it from there.
    behind: Option<OnceLock<TextureView>>,
    /// Which pixels the water has, if the reflections on the screen ask.
    marks: Option<Arc<TextureView>>,
    sky: Surface,
    lookup: Lookup,
    view: Buffer,
    sampler: Sampler,
}

pub(super) fn entry(binding: u32, resource: BindingResource<'_>) -> BindGroupEntry<'_> {
    BindGroupEntry { binding, resource }
}

pub(super) fn missing(name: &str) -> NodeError {
    NodeError::MissingResource(format!("level water {name}"))
}

impl WaterPass {
    pub(crate) fn new(
        d: &Device,
        q: &Queue,
        w: u32,
        h: u32,
        depth: TextureFormat,
        parts: WaterParts,
    ) -> Self {
        let capture = || Mutex::new(Capture::for_water(d, q, parts.shader));
        Self {
            capture: parts.mirrored.map(|detail| (capture(), detail)),
            seen: parts
                .mirrored
                .map(|_| Mutex::new(Seen::new(d, depth, &parts.pictures()))),
            // Without the view nothing reads its picture, but the layout has a place for it.
            size: if parts.mirrored.is_some() {
                [w, h]
            } else {
                [1; 2]
            },
            waves: parts.waves.map_or(0, WaterWaves::count),
            targets: OnceLock::new(),
            behind: parts.copies_bed.then(OnceLock::new),
            marks: parts.hides_rays.then(|| Arc::new(marks_of(d, [w, h]))),
            sky: Surface::sky(d, parts.waves.is_none()),
            lookup: Lookup::new(d, depth, parts),
            view: d.make_buffer(&BufferDescriptor {
                label: Some("Level water view"),
                size: size_of::<WaterView>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: d.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    /// Copies the picture as it is before the water, with the bed in it.
    fn copy_bed(&self, ctx: &mut NodeContext<'_>, r: &PassResources) -> Result<(), NodeError> {
        let Some(behind) = &self.behind else {
            return Ok(());
        };
        let picture = r.targets.hdr.as_deref().ok_or_else(|| missing("HDR"))?;
        let picture = picture.texture();
        let copy = behind.get_or_init(|| copy_of(ctx.device, picture));
        ctx.encoder.copy_texture_to_texture(
            picture.as_image_copy(),
            copy.texture().as_image_copy(),
            picture.size(),
        );
        Ok(())
    }

    fn sky_group(&self, ctx: &mut NodeContext<'_>, r: &PassResources) -> Option<BindGroup> {
        let (Some(sky), Some(table), Some(view), Some(scene), Some(matt)) = (
            r.sky_view.as_deref(),
            r.sky_table.as_deref(),
            r.view.as_ref(),
            r.scene.as_ref(),
            r.sky_matt.as_deref(),
        ) else {
            return None;
        };
        let group = ctx.bind_groups.get(&BindGroupDescriptor {
            label: Some("Level water sky"),
            layout: &self.sky.layout,
            entries: &[
                entry(0, view.sky.as_entire_binding()),
                entry(3, BindingResource::TextureView(table)),
                entry(4, scene.fog.as_entire_binding()),
                entry(5, BindingResource::TextureView(matt)),
                entry(6, self.view.as_entire_binding()),
                entry(1, BindingResource::TextureView(sky)),
                entry(2, BindingResource::Sampler(&self.sampler)),
            ],
        });
        Some(group)
    }

    fn geometry(
        &self,
        ctx: &mut NodeContext<'_>,
        r: &PassResources,
        table: &ObjectTable,
        (view, part): (&View, &MirroredPart),
        water: Entity,
        targets: &[TextureView; 2],
    ) -> Result<(), NodeError> {
        let Some((capture, detail)) = &self.capture else {
            return Ok(());
        };
        let viewer = Viewer::Coarser {
            steps: detail.steps,
        };
        let list = table.list_for(ctx.queue, None, viewer, |o| {
            o.entity != water
                && o.kind != SurfaceKind::Transparent
                && part.shows(&o.bounds)
                && (view.sizes.of(&o.bounds) >= detail.least || table.glows(o))
        });
        let sky = self.sky_group(ctx, r);
        let mut pass = begin_capture(
            ctx.encoder,
            &targets[0],
            &targets[1],
            LoadOp::Clear(Color::BLACK),
            StoreOp::Store,
        );
        capture.lock().expect("water capture").draw_list(
            (ctx.device, ctx.queue, ctx.bind_groups),
            r,
            table,
            &list,
            view.surface,
            &mut pass,
        )?;
        if let Some(group) = sky {
            pass.set_pipeline(&self.sky.pipe);
            pass.set_bind_group(0, &group, &[]);
            pass.draw_counted(0..3, 0..1);
        }
        Ok(())
    }
}

/// A texture that `picture` can be copied into and that a shader reads.
fn copy_of(device: &Device, picture: &Texture) -> TextureView {
    let copy = device.make_texture(&TextureDescriptor {
        label: Some("Level water bed"),
        size: picture.size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: picture.format(),
        usage: TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    copy.create_view(&Default::default())
}

/// A picture for the marks of the water, as large as that of the frame.
fn marks_of(device: &Device, [width, height]: [u32; 2]) -> TextureView {
    let marks = device.make_texture(&TextureDescriptor {
        label: Some("Level water marks"),
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: MARKS_FORMAT,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    marks.create_view(&Default::default())
}

impl Node for WaterPass {
    fn name(&self) -> &'static str {
        "level_water"
    }
    fn run(&self, ctx: &mut NodeContext<'_>, r: &PassResources) -> Result<(), NodeError> {
        let Some(body) = &r.water else {
            return Ok(());
        };
        let table = r.object_table()?;
        let numbers = &r.camera_lists.water_objects;
        let pieces: Vec<_> = numbers.iter().map(|i| &table.objects()[*i]).collect();
        let mut seen = self.seen.as_ref().map(|s| s.lock().expect("water seen"));
        let Some(first) = pieces.first() else {
            if let Some(seen) = &mut seen {
                seen.forget();
            }
            return Ok(());
        };
        let mut view = View::new(r, first.bounds.center.y, body, (self.size[0], self.waves));
        let is_hidden = (seen.as_mut()).is_some_and(|seen| seen.is_hidden(ctx.device, r));
        view.water.wave[3] = f32::from(u8::from(is_hidden));
        ctx.queue
            .upload_buffer(&self.view, 0, bytemuck::bytes_of(&view.water));
        let targets = self.targets.get_or_init(|| {
            [
                target(ctx.device, self.size, HDR_FORMAT),
                target(ctx.device, self.size, TextureFormat::Depth32Float),
            ]
        });
        let part = r.camera_lists.mirrored.as_ref();
        if let Some(part) = part.filter(|_| !is_hidden) {
            self.geometry(ctx, r, &table, (&view, part), body.entity, targets)?;
        }
        self.copy_bed(ctx, r)?;
        let bound = (&self.view, &self.sampler);
        r.outputs.borrow_mut().water_marks = self.marks.clone();
        let behind = self.behind.as_ref().and_then(OnceLock::get);
        let pictures = (targets, behind);
        let marks = self.marks.as_deref();
        let question = seen.as_mut().and_then(|seen| {
            let bounds: Vec<_> = pieces.iter().map(|piece| piece.bounds).collect();
            seen.question(ctx, r, &bounds)
        });
        let water: (&ObjectTable, &[_]) = (&table, &pieces);
        (self.lookup).draw(ctx, r, water, bound, pictures, marks, question.as_ref())?;
        if let Some(seen) = &mut seen {
            seen.fetch(ctx.encoder);
        }
        Ok(())
    }
}
