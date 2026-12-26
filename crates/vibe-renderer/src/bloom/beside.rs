//! The small picture of what glows just beside the picture, for bloom (REQ-RND-106, ADR-0187).
//!
//! It has half the pixels of the picture across and down, and is wider by the border on each
//! side. It holds the light above white of the glowing bodies that reach out of the picture, so
//! that their glow does not end where the picture ends. It is not drawn when nothing glows there.

use std::ops::Range;
use std::sync::Arc;

use glam::{Mat4, Vec3, Vec4};
use wgpu::{BindGroup, Buffer, BufferUsages, Color, Device, LoadOp, StoreOp, TextureView};

use super::beside_pipelines::{BesidePipelines, SAMPLES};
use crate::culling::Frustum;
use crate::graph::GraphSubmission;
use crate::objects::{DrawObject, ObjectTable, SurfaceKind};
use crate::pass::{NodeContext, NodeError, PassResources};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedQueue};

/// The size of a pixel of the small picture, in pixels of the picture.
const SMALLER: u32 = 2;
/// How wide a glowing body is drawn at least, in pixels of the small picture, with the light that
/// it has. A narrower one lies between the samples of some frames, and its glow would flicker.
const LEAST_WIDTH: f32 = 6.0;
/// Bytes of a row of [`Beside::enlarged`].
const ROW: usize = std::mem::size_of::<[f32; 4]>();

/// How many lists of an [`ObjectTable`] bloom may need in a frame.
pub const GLOW_LISTS: usize = 2;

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
struct Band {
    outer: Frustum,
    inner: Frustum,
    eye: Vec3,
    /// Pixels of the small picture that a metre has at a distance of one, or at every distance.
    pixels: f32,
    perspective: bool,
}

impl Band {
    #[allow(clippy::cast_precision_loss)]
    fn new(canvas: Canvas, resources: &PassResources) -> Self {
        let projection = resources.camera_projection_unjittered;
        let seen = projection * resources.camera_view;
        let inside = canvas.inside() as f32;
        Self {
            outer: Frustum::from_view_proj(&canvas.widened(seen, canvas.border as f32)),
            inner: Frustum::from_view_proj(&canvas.widened(seen, -inside)),
            eye: resources.camera_position,
            pixels: projection.y_axis.y.abs() * canvas.height as f32 / 2.0 / SMALLER as f32,
            perspective: projection.w_axis.w == 0.0,
        }
    }

    /// The radius with which a glowing body is drawn.
    fn radius(&self, object: &DrawObject) -> f32 {
        let away = object.bounds.center.distance(self.eye).max(0.01);
        let metre = self.pixels / if self.perspective { away } else { 1.0 };
        object.bounds.radius.max(LEAST_WIDTH / 2.0 / metre)
    }

    /// Whether a sphere reaches into the band: it is in the wide picture, and not whole in the
    /// inner part, which does without the small one.
    fn has(&self, middle: Vec3, radius: f32) -> bool {
        let sides = &self.inner.as_vec4_array()[..4];
        self.outer.intersects_sphere(middle, radius)
            && sides
                .iter()
                .any(|side| side.dot(middle.extend(1.0)) < radius)
    }
}

/// The bodies that glow in the band.
#[derive(Default)]
struct Glowing {
    /// By row: the middle, and how many times larger the body is drawn. 0 for all others.
    enlarged: Vec<[f32; 4]>,
    /// The rows that are in it.
    rows: Range<usize>,
    /// The distance of the farthest.
    farthest: f32,
}

impl Glowing {
    fn of(table: &ObjectTable, band: &Band) -> Self {
        let mut all = Self::default();
        for object in table.objects().iter().filter(|o| table.glows(o)) {
            let (middle, radius) = (object.bounds.center, band.radius(object));
            if band.has(middle, radius) {
                let larger = radius / object.bounds.radius.max(1e-6);
                all.add(object.row as usize, middle.extend(larger));
                all.farthest = all.farthest.max(middle.distance(band.eye) + radius);
            }
        }
        all
    }

    fn add(&mut self, row: usize, enlarged: Vec4) {
        if self.enlarged.len() <= row {
            self.enlarged.resize(row + 1, [0.0; 4]);
        }
        self.enlarged[row] = enlarged.to_array();
        self.rows = if self.rows.is_empty() {
            row..row + 1
        } else {
            self.rows.start.min(row)..self.rows.end.max(row + 1)
        };
    }

    fn has(&self, object: &DrawObject) -> bool {
        let row = self.enlarged.get(object.row as usize);
        row.is_some_and(|row| row[3] > 0.0)
    }

    /// Whether a body may hide one of these from the camera, in the band.
    fn may_be_hidden_by(&self, object: &DrawObject, band: &Band) -> bool {
        let bounds = &object.bounds;
        object.kind != SurfaceKind::Transparent
            && !self.has(object)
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
    depth: TextureView,
    /// The matrix of the wide picture.
    wide_view_proj: Buffer,
    enlarged: Buffer,
    left: Left,
}

/// What the last frame has left in the small picture.
enum Left {
    Nothing,
    /// The frame cleared it, if the queue took that frame.
    Cleared(Option<Arc<GraphSubmission>>),
    Light,
}

impl Left {
    fn is_nothing(&self) -> bool {
        match self {
            Self::Nothing => true,
            // What cannot be known counts as done, or the pass would run in every frame.
            Self::Cleared(Some(frame)) => !frame.refused() && !frame.pending(),
            Self::Cleared(None) => true,
            Self::Light => false,
        }
    }
}

impl Beside {
    pub fn new(device: &Device, canvas: Canvas) -> Self {
        let (view, samples, depth) = textures(device, canvas);
        Self {
            canvas,
            pipelines: BesidePipelines::new(device),
            view,
            samples,
            depth,
            wide_view_proj: device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Glow Beside Camera Buffer"),
                size: std::mem::size_of::<Mat4>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            enlarged: rows_buffer(device, 1),
            // A new texture is black.
            left: Left::Nothing,
        }
    }

    pub fn view(&self) -> &TextureView {
        &self.view
    }

    /// Makes the pictures again for another size, and keeps the pipelines.
    pub fn fit(&mut self, device: &Device, canvas: Canvas) {
        if self.canvas != canvas {
            self.canvas = canvas;
            (self.view, self.samples, self.depth) = textures(device, canvas);
            self.left = Left::Nothing;
        }
    }

    /// Draws what glows beside the picture of this frame.
    pub fn draw(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        exposure: &Buffer,
    ) -> Result<(), NodeError> {
        let band = Band::new(self.canvas, resources);
        // Without a table of objects, nothing glows.
        let table = resources.object_table().ok();
        let glowing = table.as_ref().map(|table| Glowing::of(table, &band));
        let glowing = glowing.filter(|glowing| !glowing.rows.is_empty());
        let (Some(table), Some(glowing)) = (table, glowing) else {
            if !self.left.is_nothing() {
                // One pass clears what the frame before has left.
                self.start(ctx);
                self.left = Left::Cleared(resources.submission.clone());
            }
            return Ok(());
        };
        self.left = Left::Light;
        let hiding = table.list(ctx.queue, Some(band.eye), |object| {
            glowing.may_be_hidden_by(object, &band)
        });
        let shining = table.list(ctx.queue, None, |object| glowing.has(object));
        let group = self.write(ctx, resources, &glowing, exposure)?;
        self.pipelines.need_untextured(ctx.device, ctx.queue);
        let mut pass = self.start(ctx);
        pass.set_bind_group(0, &group, &[]);
        let material = self.pipelines.untextured().map(|group| (2, group));
        table.draw(&mut pass, &hiding, 1, material, |o| self.pipelines.hide(o));
        table.draw(&mut pass, &shining, 1, material, |o| self.pipelines.glow(o));
        Ok(())
    }

    /// Writes what the shader reads of this frame, and binds it.
    #[allow(clippy::cast_precision_loss)]
    fn write(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        glowing: &Glowing,
        exposure: &Buffer,
    ) -> Result<BindGroup, NodeError> {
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
        let buffers = [
            &self.wide_view_proj,
            resources.view()?.camera.as_ref(),
            &self.enlarged,
            resources.scene()?.fog.as_ref(),
            exposure,
        ];
        Ok(self.pipelines.bind_group(ctx.bind_groups, buffers))
    }

    /// Begins the pass, with nothing in the small picture.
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
                depth_ops: Some(wgpu::Operations {
                    load: LoadOp::Clear(1.0),
                    store: StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }
}

/// The small picture, its samples and their depth.
fn textures(device: &Device, canvas: Canvas) -> (TextureView, TextureView, TextureView) {
    let (width, height) = canvas.wide();
    let small = ((width / SMALLER).max(1), (height / SMALLER).max(1));
    let light = wgpu::TextureFormat::Rgba16Float;
    (
        texture(device, small, light, 1),
        texture(device, small, light, SAMPLES),
        texture(device, small, wgpu::TextureFormat::Depth32Float, SAMPLES),
    )
}

/// A texture to draw into. One without samples can be read.
pub(super) fn texture(
    device: &Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    samples: u32,
) -> TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if samples == 1 {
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

#[cfg(test)]
mod tests {
    use super::{GraphSubmission, Left};
    use std::sync::Arc;

    // REQ-RND-107: a frame that was refused has not cleared the light of the frame before it.
    #[test]
    fn req_rnd_107_only_a_frame_that_was_taken_has_cleared_the_small_picture() {
        let after = |answer: Option<Option<bool>>| {
            let frame = Arc::new(GraphSubmission::default());
            if let Some(taken) = answer {
                frame.finish(taken);
            }
            Left::Cleared(Some(frame)).is_nothing()
        };
        assert!(!after(Some(Some(false))), "refused");
        assert!(!after(None), "never given to the queue");
        assert!(after(Some(Some(true))) && after(Some(None)));
        assert!(Left::Nothing.is_nothing() && !Left::Light.is_nothing());
    }
}
