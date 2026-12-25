//! Draw the reflected sky and objects, then shade only the visible triangles of the water.
use super::pipeline::{target, Surface};
use super::visible::WaterPieces;
use crate::culling::Frustum;
use crate::objects::{DrawObject, ObjectTable, SurfaceKind};
use crate::pass::{Node, NodeContext, NodeError, PassResources};
use crate::pbr::{CameraUniformPbr, SurfaceShader};
use crate::reflection_probes::{begin_capture, Capture};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass, CountedQueue};
use crate::HDR_FORMAT;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::{Mutex, OnceLock};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindingResource, Buffer, BufferDescriptor,
    BufferUsages, Color, Device, FilterMode, IndexFormat, LoadOp, Operations, Queue,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor, Sampler,
    SamplerDescriptor, StoreOp, TextureFormat, TextureView,
};

/// Guard band for lookups displaced by the ripple normal.
pub(super) const GUARD: f32 = 1.06;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Camera {
    main: [[f32; 4]; 4],
    reflected: [[f32; 4]; 4],
    inverse_reflected: [[f32; 4]; 4],
    eye: [f32; 4],
    incident: [f32; 4],
    wave: [f32; 4],
}

struct View {
    camera: Camera,
    surface: CameraUniformPbr,
    frustum: Frustum,
    height: f32,
}

impl View {
    fn new(r: &PassResources, height: f32, ripple: f32, time: f32) -> Self {
        let flip = Mat4::from_scale_rotation_translation(
            Vec3::new(1., -1., 1.),
            glam::Quat::IDENTITY,
            Vec3::Y * (2. * height),
        );
        let view = r.camera_view * flip;
        let eye = flip.transform_point3(r.camera_position);
        let projection =
            Mat4::from_scale(Vec3::new(1. / GUARD, 1. / GUARD, 1.)) * r.camera_projection;
        let reflected = projection * view;
        let camera = Camera {
            main: (r.camera_projection * r.camera_view).to_cols_array_2d(),
            reflected: reflected.to_cols_array_2d(),
            inverse_reflected: reflected.inverse().to_cols_array_2d(),
            eye: r.camera_position.extend(1.).to_array(),
            incident: (-r.camera_view.row(2).truncate())
                .extend(r.camera_projection.w_axis.w)
                .to_array(),
            wave: [ripple, time, height, 0.],
        };
        let mut surface = CameraUniformPbr::from_matrices(view, projection, eye);
        surface.exposure[1] = height;
        Self {
            camera,
            surface,
            frustum: Frustum::from_view_proj(&reflected),
            height,
        }
    }
}

pub(crate) struct WaterPass {
    capture: Mutex<Capture>,
    size: [u32; 2],
    targets: OnceLock<[TextureView; 2]>,
    pieces: Mutex<WaterPieces>,
    sky: Surface,
    compose: Surface,
    camera: Buffer,
    sampler: Sampler,
    air: bool,
    /// Whether the water is seen through the light in the air.
    lit_air: bool,
}

fn entry(binding: u32, resource: BindingResource<'_>) -> BindGroupEntry<'_> {
    BindGroupEntry { binding, resource }
}

impl WaterPass {
    pub(crate) fn new(
        d: &Device,
        q: &Queue,
        w: u32,
        h: u32,
        depth: TextureFormat,
        shader: SurfaceShader,
    ) -> Self {
        Self {
            capture: Mutex::new(Capture::for_water(d, q, shader)),
            size: [w, h],
            targets: OnceLock::new(),
            pieces: Mutex::default(),
            sky: Surface::sky(d),
            compose: Surface::lookup(d, depth, (shader.air, shader.lit_air)),
            camera: d.make_buffer(&BufferDescriptor {
                label: Some("Level water camera"),
                size: size_of::<Camera>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: d.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            air: shader.air,
            lit_air: shader.lit_air,
        }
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
                entry(6, self.camera.as_entire_binding()),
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
        view: &View,
        body: crate::WaterBody,
        targets: &[TextureView; 2],
    ) -> Result<(), NodeError> {
        let list = table.list(ctx.queue, None, |o| {
            let b = o.bounds;
            o.entity != body.entity
                && o.kind != SurfaceKind::Transparent
                && b.center.y + b.half_size.y >= view.height
                && view.frustum.intersects_sphere(b.center, b.radius)
        });
        let sky = self.sky_group(ctx, r);
        let mut pass = begin_capture(
            ctx.encoder,
            &targets[0],
            &targets[1],
            LoadOp::Clear(Color::BLACK),
            StoreOp::Store,
        );
        self.capture.lock().expect("water capture").draw_list(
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

    fn surface_group(
        &self,
        ctx: &mut NodeContext<'_>,
        r: &PassResources,
        table: &ObjectTable,
        targets: &[TextureView; 2],
    ) -> Result<BindGroup, NodeError> {
        let sky = r
            .sky_matt
            .as_deref()
            .ok_or_else(|| NodeError::MissingResource("level water irradiance".into()))?;
        let fog = &r.scene()?.fog;
        let mut entries = vec![
            entry(0, self.camera.as_entire_binding()),
            entry(2, BindingResource::Sampler(&self.sampler)),
            entry(3, BindingResource::TextureView(&targets[0])),
            entry(4, BindingResource::TextureView(&targets[1])),
            entry(5, table.model_buffer().as_entire_binding()),
            entry(6, fog.as_entire_binding()),
            entry(7, BindingResource::TextureView(sky)),
        ];
        let outputs = r.outputs.borrow();
        let missing = || NodeError::MissingResource("level water air".into());
        if self.lit_air {
            // The air of the sky is in the same texture.
            let lit = outputs.lit_air.as_ref().ok_or_else(missing)?;
            entries.extend(
                (8..)
                    .zip(lit.bindings())
                    .map(|(at, bound)| entry(at, bound)),
            );
        } else if self.air {
            let (volume, sampler) = outputs.air.as_ref().ok_or_else(missing)?;
            entries.extend([
                entry(8, BindingResource::TextureView(volume)),
                entry(9, BindingResource::Sampler(sampler)),
            ]);
        }
        Ok(ctx.bind_groups.get(&BindGroupDescriptor {
            label: Some("Level water surface"),
            layout: &self.compose.layout,
            entries: &entries,
        }))
    }

    fn lookup(
        &self,
        ctx: &mut NodeContext<'_>,
        r: &PassResources,
        table: &ObjectTable,
        pieces: &[&DrawObject],
        targets: &[TextureView; 2],
    ) -> Result<(), NodeError> {
        let hdr = r
            .targets
            .hdr
            .as_deref()
            .ok_or_else(|| NodeError::MissingResource("level water HDR".into()))?;
        let depth = r
            .targets
            .depth
            .as_deref()
            .ok_or_else(|| NodeError::MissingResource("level water depth".into()))?;
        let group = self.surface_group(ctx, r, table, targets)?;
        let mut pass = ctx.encoder.start_render_pass(&RenderPassDescriptor {
            label: Some("Level water surface"),
            color_attachments: &[Some(color(hdr, LoadOp::Load))],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.compose.pipe);
        pass.set_bind_group(0, &group, &[]);
        for o in pieces {
            pass.set_vertex_buffer(0, o.vertex_buffer.slice(..));
            pass.set_index_buffer(o.index_buffer.slice(..), IndexFormat::Uint32);
            pass.draw_indexed_counted(o.indices.clone(), 0, o.row..o.row + 1);
        }
        Ok(())
    }
}

fn color(v: &TextureView, load: LoadOp<Color>) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view: v,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load,
            store: StoreOp::Store,
        },
    }
}

impl Node for WaterPass {
    fn name(&self) -> &'static str {
        "level_water"
    }
    fn run(&self, ctx: &mut NodeContext<'_>, r: &PassResources) -> Result<(), NodeError> {
        let Some(body) = r.water else {
            return Ok(());
        };
        let main = Frustum::from_view_proj(&(r.camera_projection * r.camera_view));
        let table = r.object_table()?;
        let pieces = self.pieces.lock().expect("water pieces").visible(
            &table,
            body.entity,
            &main,
            r.camera_position.y,
        );
        let Some(first) = pieces.first() else {
            return Ok(());
        };
        let view = View::new(
            r,
            first.bounds.center.y,
            body.water.ripples.clamp(0., 2.),
            body.time.unwrap_or_default(),
        );
        ctx.queue
            .upload_buffer(&self.camera, 0, bytemuck::bytes_of(&view.camera));
        let targets = self.targets.get_or_init(|| {
            [
                target(ctx.device, self.size, HDR_FORMAT),
                target(ctx.device, self.size, TextureFormat::Depth32Float),
            ]
        });
        self.geometry(ctx, r, &table, &view, body, targets)?;
        self.lookup(ctx, r, &table, &pieces, targets)
    }
}
