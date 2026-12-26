//! The small picture of what glows just beside the picture, for bloom (REQ-RND-106, ADR-0187).
//!
//! It has half the pixels of the picture across and down, and is wider by the border on each
//! side. It holds the light above white of the glowing bodies that reach out of the picture, so
//! that their glow does not end where the picture ends. It is not drawn when nothing glows there.

pub(super) mod hidden;

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::{BindGroup, Buffer, BufferUsages, Color, Device, LoadOp, StoreOp, TextureView};

use self::hidden::{rows_behind, Small};
use super::beside_pipelines::{BesidePipelines, SAMPLES};
use crate::culling::Frustum;
use crate::objects::{DrawObject, ObjectTable, SurfaceKind};
use crate::pass::{NodeContext, NodeError, PassResources};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedQueue};

/// The size of a pixel of the small picture, in pixels of the picture.
const SMALLER: u32 = 2;
/// How wide a glowing body is drawn at least, in pixels of the small picture, with the light that
/// it has. A narrower one lies between the samples of some frames, and its glow would flicker.
const LEAST_WIDTH: f32 = 6.0;
/// How far from a pixel the filter of bloom reads this picture, in its own pixels: one for the
/// place in the filter, one for the four pixels that are read there, and one for a body that
/// covers a part of a pixel.
const REACH: f32 = 3.0;
/// Bytes of a row of [`Beside::enlarged`].
const ROW: usize = std::mem::size_of::<Enlarged>();

/// How many lists of an [`ObjectTable`] bloom may need in a frame.
pub const GLOW_LISTS: usize = 4;

/// The size of the picture, and the pixels around it on each side that count for the glow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Canvas {
    pub width: u32,
    pub height: u32,
    pub border: u32,
}

impl Canvas {
    /// The size with the border.
    pub fn wide(self) -> (u32, u32) {
        (self.width + 2 * self.border, self.height + 2 * self.border)
    }

    /// Pixels inside the picture over which the small picture takes over.
    pub fn inside(self) -> u32 {
        self.border / 2
    }

    /// What the camera sees in the picture, made wider by `pixels` on each side.
    #[allow(clippy::cast_precision_loss)]
    fn widened(self, seen: Mat4, pixels: f32) -> Mat4 {
        let part = |size: u32| size as f32 / (size as f32 + 2.0 * pixels).max(1.0);
        Mat4::from_scale(Vec3::new(part(self.width), part(self.height), 1.0)) * seen
    }
}

/// The band around the edge of the picture, as the camera sees it.
pub(super) struct Band {
    outer: Frustum,
    inner: Frustum,
    eye: Vec3,
    view: Mat4,
    /// Pixels of the small picture that a metre has at a distance of one, or at every distance.
    pixels: f32,
    perspective: bool,
}

impl Band {
    /// The band of a camera with a projection and a view, which stands at `eye`.
    #[allow(clippy::cast_precision_loss)]
    pub fn new(canvas: Canvas, projection: Mat4, view: Mat4, eye: Vec3) -> Self {
        let seen = projection * view;
        let inside = canvas.inside() as f32;
        Self {
            outer: Frustum::from_view_proj(&canvas.widened(seen, canvas.border as f32)),
            inner: Frustum::from_view_proj(&canvas.widened(seen, -inside)),
            eye,
            view,
            pixels: projection.y_axis.y.abs() * canvas.height as f32 / 2.0 / SMALLER as f32,
            perspective: projection.w_axis.w == 0.0,
        }
    }

    /// How large a pixel of the small picture is at a place, in metres.
    fn pixel(&self, place: Vec3) -> f32 {
        let away = place.distance(self.eye).max(0.01);
        if self.perspective {
            away / self.pixels
        } else {
            1.0 / self.pixels
        }
    }

    /// The radius with which a glowing body is drawn.
    pub fn radius(&self, middle: Vec3, radius: f32) -> f32 {
        radius.max(LEAST_WIDTH / 2.0 * self.pixel(middle))
    }

    /// The sides of the picture at which bloom may read the light of a sphere that is drawn into
    /// the small picture, a bit for each: left, right, bottom and top. At a corner there are two.
    ///
    /// This is the test of [`Self::has`] with [`REACH`] more, so each sphere in the band has a side.
    pub fn sides(&self, middle: Vec3, radius: f32) -> u32 {
        let reach = radius + REACH * self.pixel(middle);
        let sides = self.inner.as_vec4_array().into_iter().take(4).enumerate();
        let near = sides.filter(|(_, side)| side.dot(middle.extend(1.0)) < reach);
        near.fold(0, |all, (side, _)| all | 1 << side)
    }

    /// Where the camera sees a sphere of a few pixels, in pixels of the small picture.
    fn small(&self, row: usize, middle: Vec3, radius: f32) -> Small {
        let seen = self.view.transform_point3(middle);
        let deep = -seen.z;
        // A sphere beside the line of sight is seen longer than wide.
        let (nearer, longer) = if self.perspective {
            let deep = deep.max(1e-3);
            (self.pixels / deep, seen.length() / deep)
        } else {
            (self.pixels, 1.0)
        };
        Small {
            row,
            place: seen.truncate() * nearer,
            // The shader reads the depth up to one pixel and a half from a point.
            reach: radius * nearer * longer + 1.5,
            front: deep - radius,
        }
    }

    /// Whether a sphere reaches into the band: it is in the wide picture, and not whole in the
    /// inner part, which does without the small one.
    pub fn has(&self, middle: Vec3, radius: f32) -> bool {
        let sides = &self.inner.as_vec4_array()[..4];
        self.outer.intersects_sphere(middle, radius)
            && sides
                .iter()
                .any(|side| side.dot(middle.extend(1.0)) < radius)
    }
}

/// How a glowing body is drawn, as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
struct Enlarged {
    middle: [f32; 3],
    /// How many times larger it is drawn. 0 for a body that is not among these.
    larger: f32,
    /// The radius that it has.
    radius: f32,
    _padding: [f32; 3],
}

/// The bodies that glow in the band.
#[derive(Default)]
struct Glowing {
    /// By row.
    enlarged: Vec<Enlarged>,
    /// Those that are drawn wider than they are.
    small: Vec<Small>,
    /// The rows of those that another small one may hide, from the first to the last.
    behind: Vec<usize>,
    /// The rows that are in it.
    rows: Range<usize>,
    /// The distance of the farthest.
    farthest: f32,
    /// [`Band::sides`] of all.
    sides: u32,
}

impl Glowing {
    fn of(table: &ObjectTable, band: &Band) -> Self {
        let mut all = Self::default();
        for object in table.objects().iter().filter(|o| table.glows(o)) {
            let middle = object.bounds.center;
            let radius = band.radius(middle, object.bounds.radius);
            if band.has(middle, radius) {
                let enlarged = Enlarged {
                    middle: middle.to_array(),
                    larger: radius / object.bounds.radius.max(1e-6),
                    radius: object.bounds.radius,
                    ..Default::default()
                };
                all.add(object.row as usize, enlarged);
                let small = band.small(object.row as usize, middle, object.bounds.radius);
                all.small.extend((enlarged.larger > 1.0).then_some(small));
                all.farthest = all.farthest.max(middle.distance(band.eye) + radius);
                all.sides |= band.sides(middle, radius);
            }
        }
        all.behind = rows_behind(&all.small).collect();
        all.behind.sort_unstable();
        all
    }

    fn add(&mut self, row: usize, enlarged: Enlarged) {
        if self.enlarged.len() <= row {
            self.enlarged.resize(row + 1, Enlarged::default());
        }
        self.enlarged[row] = enlarged;
        self.rows = if self.rows.is_empty() {
            row..row + 1
        } else {
            self.rows.start.min(row)..self.rows.end.max(row + 1)
        };
    }

    fn has(&self, object: &DrawObject) -> bool {
        let row = self.enlarged.get(object.row as usize);
        row.is_some_and(|row| row.larger > 0.0)
    }

    /// Whether a body is one of these that another small one may hide.
    fn is_behind(&self, object: &DrawObject) -> bool {
        self.behind.binary_search(&(object.row as usize)).is_ok()
    }

    /// Whether a body is one of these and is drawn wider than it is.
    fn widens(&self, object: &DrawObject) -> bool {
        let row = self.enlarged.get(object.row as usize);
        row.is_some_and(|row| row.larger > 1.0)
    }

    /// Whether a body may hide one of these from the camera, in the band. One that glows hides
    /// others too, where it is drawn as wide as it is.
    fn may_be_hidden_by(&self, object: &DrawObject, band: &Band) -> bool {
        let bounds = &object.bounds;
        object.kind != SurfaceKind::Transparent
            && !self.widens(object)
            && bounds.center.distance(band.eye) - bounds.radius < self.farthest
            && band.has(bounds.center, bounds.radius)
    }
}

/// The small picture, and what draws it.
pub(super) struct Beside {
    canvas: Canvas,
    pipelines: BesidePipelines,
    /// What bloom reads.
    view: TextureView,
    samples: TextureView,
    /// The nearest of the bodies that hide.
    depth: TextureView,
    /// The nearest of the bodies that are drawn wider than they are, where they are. They hide
    /// each other, and are not in `depth`, so that none hides itself.
    small_depth: TextureView,
    /// The matrix of the wide picture.
    wide_view_proj: Buffer,
    enlarged: Buffer,
    /// The sides of the picture that have a lamp in this frame. The small picture is read only
    /// there. Without one it is not drawn, and what an earlier frame has left does not matter.
    sides: u32,
}

impl Beside {
    pub fn new(device: &Device, canvas: Canvas) -> Self {
        let [view, samples, depth, small_depth] = textures(device, canvas);
        Self {
            canvas,
            pipelines: BesidePipelines::new(device),
            view,
            samples,
            depth,
            small_depth,
            wide_view_proj: device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Glow Beside Camera Buffer"),
                size: std::mem::size_of::<Mat4>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            enlarged: rows_buffer(device, 1),
            sides: 0,
        }
    }

    /// The small picture, when this frame has drawn into it.
    pub fn view(&self) -> Option<&TextureView> {
        (self.sides != 0).then_some(&self.view)
    }

    /// The sides of the picture at which this frame has lamps, as [`Band::sides`] gives them.
    pub fn sides(&self) -> u32 {
        self.sides
    }

    /// Makes the pictures again for another size, and keeps the pipelines.
    pub fn fit(&mut self, device: &Device, canvas: Canvas) {
        if self.canvas != canvas {
            self.canvas = canvas;
            [self.view, self.samples, self.depth, self.small_depth] = textures(device, canvas);
        }
    }

    /// Draws what glows beside the picture of this frame.
    pub fn draw(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        exposure: &Buffer,
    ) -> Result<(), NodeError> {
        let band = Band::new(
            self.canvas,
            resources.camera_projection_unjittered,
            resources.camera_view,
            resources.camera_position,
        );
        // Without a table of objects, nothing glows.
        let table = resources.object_table().ok();
        let glowing = table.as_ref().map(|table| Glowing::of(table, &band));
        let glowing = glowing.filter(|glowing| !glowing.rows.is_empty());
        self.sides = glowing.as_ref().map_or(0, |glowing| glowing.sides);
        let (Some(table), Some(glowing)) = (table, glowing) else {
            return Ok(());
        };
        let hiding = table.list(ctx.queue, Some(band.eye), |object| {
            glowing.may_be_hidden_by(object, &band)
        });
        let some_behind = !glowing.behind.is_empty();
        let small =
            some_behind.then(|| table.list(ctx.queue, None, |object| glowing.widens(object)));
        let behind =
            some_behind.then(|| table.list(ctx.queue, None, |object| glowing.is_behind(object)));
        let shining = table.list(ctx.queue, None, |object| {
            glowing.has(object) && !glowing.is_behind(object)
        });
        let [group, hide_group] = self.write(ctx, resources, &glowing, exposure)?;
        self.pipelines.need_untextured(ctx.device, ctx.queue);
        let material = self.pipelines.untextured().map(|group| (2, group));
        let depths = [(Some(hiding), &self.depth), (small, &self.small_depth)];
        for (hiding, depth) in depths {
            let Some(hiding) = hiding else { continue };
            let mut pass = start_hiding(ctx, depth);
            pass.set_bind_group(0, &hide_group, &[]);
            table.draw(&mut pass, &hiding, 1, material, |o| self.pipelines.hide(o));
        }
        let mut pass = self.start(ctx);
        pass.set_bind_group(0, &group, &[]);
        for (list, behind) in [(Some(shining), false), (behind, true)] {
            let Some(list) = list else { continue };
            let pipeline = |object: &DrawObject| self.pipelines.glow(object, behind);
            table.draw(&mut pass, &list, 1, material, pipeline);
        }
        Ok(())
    }

    /// Writes what the shader reads of this frame, and binds it for what glows and for what hides.
    #[allow(clippy::cast_precision_loss)]
    fn write(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        glowing: &Glowing,
        exposure: &Buffer,
    ) -> Result<[BindGroup; 2], NodeError> {
        let rows = glowing.enlarged.len();
        if self.enlarged.size() < (rows * ROW) as u64 {
            self.enlarged = rows_buffer(ctx.device, rows.next_power_of_two());
        }
        let first = (glowing.rows.start * ROW) as u64;
        let bytes = bytemuck::cast_slice(&glowing.enlarged[glowing.rows.clone()]);
        ctx.queue.upload_buffer(&self.enlarged, first, bytes);
        let seen = resources.camera_projection_unjittered * resources.camera_view;
        let wide = self.canvas.widened(seen, self.canvas.border as f32);
        let bytes = wide.to_cols_array();
        ctx.queue
            .upload_buffer(&self.wide_view_proj, 0, bytemuck::cast_slice(&bytes));
        let read = [
            self.wide_view_proj.as_entire_binding(),
            resources.view()?.camera.as_entire_binding(),
            self.enlarged.as_entire_binding(),
            resources.scene()?.fog.as_entire_binding(),
            exposure.as_entire_binding(),
            wgpu::BindingResource::TextureView(&self.depth),
            wgpu::BindingResource::TextureView(&self.small_depth),
        ];
        Ok([&read[..], &read[..1]].map(|read| self.pipelines.bind_group(ctx.bind_groups, read)))
    }

    /// Begins the pass for the light, with nothing in the small picture. It only reads the depth.
    fn start<'a>(&self, ctx: &'a mut NodeContext<'_>) -> wgpu::RenderPass<'a> {
        ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Glow Beside Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.samples,
                resolve_target: Some(&self.view),
                ops: wgpu::Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Discard,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }
}

/// Begins the pass for the depth of what hides.
fn start_hiding<'a>(ctx: &'a mut NodeContext<'_>, depth: &TextureView) -> wgpu::RenderPass<'a> {
    ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Glow Beside Depth Pass"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: LoadOp::Clear(1.0),
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// The small picture, its samples, and the two depths.
fn textures(device: &Device, canvas: Canvas) -> [TextureView; 4] {
    let (width, height) = canvas.wide();
    let small = ((width / SMALLER).max(1), (height / SMALLER).max(1));
    let light = wgpu::TextureFormat::Rgba16Float;
    let depth = wgpu::TextureFormat::Depth32Float;
    [
        texture(device, small, light, 1),
        texture(device, small, light, SAMPLES),
        texture(device, small, depth, SAMPLES),
        texture(device, small, depth, SAMPLES),
    ]
}

/// A texture to draw into, and to read if it is a depth or has no samples.
pub(super) fn texture(
    device: &Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    samples: u32,
) -> TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if samples == 1 || format.is_depth_stencil_format() {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    }
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Glow Beside Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn rows_buffer(device: &Device, rows: usize) -> Buffer {
    device.make_buffer(&wgpu::BufferDescriptor {
        label: Some("Glow Beside Rows Buffer"),
        size: (rows * ROW) as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
