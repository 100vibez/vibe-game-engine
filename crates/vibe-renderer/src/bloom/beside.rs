//! The small picture of what glows just beside the picture, for bloom (REQ-RND-106, ADR-0187).
//!
//! It has half the pixels of the picture across and down, and is wider by the border on each
//! side. It holds the light above white of what glows and reaches out of the picture, so that its
//! glow does not end where the picture ends: solid bodies and the sun, and over them what is seen
//! through. It is not drawn when nothing glows there.

mod band;
mod glowing;
pub(super) mod hidden;
mod lists;
mod over;
mod pictures;
mod smooth;
mod sun;
pub(super) mod wider;

use glam::{Mat4, Vec3};
use wgpu::{BindGroup, Buffer, BufferUsages, Device, LoadOp, TextureView};

pub(super) use self::band::Band;
use self::glowing::Glowing;
use self::lists::{Lists, Scene};
use self::over::Over;
use self::pictures::{start_hiding, start_light, Pictures};
use self::smooth::{Smooth, Wide};
use self::sun::{SunDisc, SunPass};
use self::wider::Enlarged;
use super::beside_pipelines::BesidePipelines;
use crate::look::LookRows;
use crate::objects::{DrawObject, ObjectTable, SurfaceKind};
use crate::pass::{NodeContext, NodeError, PassResources, SpriteGroups};
use crate::pipeline_builder::Unmade;
use crate::slots::Exposure;
use crate::sprite::SpriteFrame;
use crate::work::{CountedDevice, CountedQueue};

/// The size of a pixel of the small picture, in pixels of the picture.
const SMALLER: u32 = 2;
/// How wide a glowing body is drawn at least, in pixels of the small picture, with the light that
/// it has. A narrower one lies between the samples of some frames, and its glow would flicker.
pub(super) const LEAST_WIDTH: f32 = 6.0;
/// Bytes of a row of [`Beside::enlarged`].
const ROW: usize = std::mem::size_of::<Enlarged>();

/// How many lists of an [`ObjectTable`] bloom may need in a frame.
pub const GLOW_LISTS: usize = 6;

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

/// The small picture, and what draws it.
pub(super) struct Beside {
    canvas: Canvas,
    pipelines: BesidePipelines,
    /// Made in the first frame of a size that has a light beside the picture. Most scenes by day
    /// have none, and these are most of the memory of the border.
    pictures: Option<Pictures>,
    /// The matrix of the wide picture.
    wide_view_proj: Buffer,
    enlarged: Buffer,
    /// A table of looks without any, for a scene that has none. Made when one is drawn.
    no_looks: Option<Buffer>,
    sun: SunPass,
    over: Over,
    smooth: Smooth,
    /// Whether the picture of the frame is smoothed over time.
    is_smoothed: bool,
    /// The sides of the picture that have a lamp in this frame. The small picture is read only
    /// there. Without one it is not drawn, and what an earlier frame has left does not matter.
    sides: u32,
}

impl Beside {
    pub fn new(device: &Device, canvas: Canvas) -> Self {
        let pipelines = BesidePipelines::new(device);
        Self {
            canvas,
            over: Over::new(pipelines.shader.clone()),
            pipelines,
            sun: SunPass::default(),
            smooth: Smooth::new(device),
            is_smoothed: false,
            pictures: None,
            wide_view_proj: device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Glow Beside Camera Buffer"),
                size: std::mem::size_of::<Wide>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            enlarged: rows_buffer(device, 1),
            no_looks: None,
            sides: 0,
        }
    }

    /// The small picture, when this frame has drawn into it.
    pub fn view(&self) -> Option<&TextureView> {
        let pictures = self.pictures.as_ref().filter(|_| self.sides != 0);
        pictures.map(|pictures| &pictures.kept.glow)
    }

    /// The sides of the picture at which this frame has lamps, as [`Band::sides`] gives them.
    pub fn sides(&self) -> u32 {
        self.sides
    }

    /// Forgets the pictures of another size, and keeps the pipelines.
    pub fn fit(&mut self, canvas: Canvas) {
        if self.canvas != canvas {
            self.canvas = canvas;
            self.pictures = None;
            self.smooth.forget();
            self.over.forget_size();
        }
    }

    /// The pipelines that a frame needs for something that no frame had before.
    pub fn unmade(&self, resources: &PassResources, is_smoothed: bool) -> Option<Unmade> {
        let has_sprites = resources.sprites.is_some();
        let table = resources.object_table().ok();
        let is_seen_through = |o: &DrawObject| o.kind == SurfaceKind::Transparent;
        let has_glass = || table.is_some_and(|table| table.objects().iter().any(is_seen_through));
        if let Some(make) = self.over.unmade(has_sprites, is_smoothed) {
            if has_sprites || has_glass() {
                return Some(Unmade::new("glow seen through", |gpu| make(gpu.device)));
            }
        }
        let sun = resources.air.as_ref().and_then(|air| air.sun);
        let make = self.sun.unmade().filter(|_| sun.is_some())?;
        Some(Unmade::new("glow of the sun", |gpu| make(gpu.device)))
    }

    /// Draws what glows beside the picture of this frame.
    pub fn draw(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        (exposure, is_smoothed): (&Buffer, bool),
    ) -> Result<(), NodeError> {
        self.is_smoothed = is_smoothed;
        let band = Band::new(
            self.canvas,
            resources.camera_projection_unjittered,
            resources.camera_view,
            resources.camera_position,
        );
        let table = resources.object_table().ok();
        let table = table.as_deref();
        let sprites = resources.sprites.as_ref();
        let sprites = sprites.filter(|sprites| !sprites.runs.is_empty());
        let sun = SunDisc::of(resources, &band);
        let glowing = glowing(table, (sprites, brightest(resources)), sun.as_ref(), &band);
        if glowing.sides == 0 {
            self.sides = 0;
            self.smooth.dark(resources.frame_index);
            return Ok(());
        }
        let has_over = glowing.is_seen_through || sprites.is_some();
        let lists = table.map(|table| Lists::of(ctx, table, (&glowing, has_over), &band));
        let scene = table.zip(lists.as_ref());
        let make = || Pictures::new(ctx.device, self.canvas);
        let pictures = self.pictures.get_or_insert_with(make).clone();
        let pictures = &pictures;
        let wide = self.write_wide(ctx, resources, glowing.sides);
        let groups = self.write(ctx, resources, &glowing, (exposure, pictures))?;
        let read = (&self.wide_view_proj, exposure, &pictures.depth);
        let sun = sun.map(|disc| self.sun.write(ctx, resources, &disc, read));
        let sun = sun.transpose()?;
        let sprites = sprites.filter(|_| has_over);
        let read = (&pictures.depth, exposure);
        let written =
            sprites.map(|sprites| self.write_sprites(ctx, resources, (sprites, &wide), read));
        let sprites = sprites.zip(written.transpose()?);
        // Nothing fails from here on, so whoever compares the sides sees each change.
        self.sides = glowing.sides;
        self.pipelines.need_untextured(ctx.device, ctx.queue);
        self.draw_depths(ctx, scene, &groups, pictures);
        self.draw_light(ctx, scene, (&groups, sun.as_ref()), (pictures, has_over));
        if has_over {
            let size = small_size(self.canvas);
            self.over.need_samples(ctx.device, size);
            self.draw_over(ctx, scene, (&groups, sprites.as_ref()), pictures)?;
            self.over
                .lay(ctx, &pictures.samples, exposure, &pictures.view);
        }
        let read = (&self.wide_view_proj, &pictures.view, &pictures.places);
        self.smooth
            .run(ctx, resources.frame_index, read, &pictures.kept);
        Ok(())
    }

    /// Writes the cameras of the small picture.
    fn write_wide(&self, ctx: &NodeContext<'_>, resources: &PassResources, sides: u32) -> Wide {
        let last = self.smooth.before(resources.frame_index);
        let wide = Wide::of(resources, self.canvas, (self.is_smoothed, last), sides);
        ctx.queue
            .upload_buffer(&self.wide_view_proj, 0, bytemuck::bytes_of(&wide));
        wide
    }

    /// The textures of a material without any, as a group for [`ObjectTable::draw`].
    fn material(&self) -> Option<(u32, &BindGroup)> {
        self.pipelines.untextured().map(|group| (2, group))
    }

    /// Draws what hides the bodies that glow. Also without any, the depth of an earlier frame goes.
    fn draw_depths(
        &self,
        ctx: &mut NodeContext<'_>,
        scene: Scene<'_>,
        groups: &Groups,
        pictures: &Pictures,
    ) {
        let hiding = scene.map(|(table, lists)| (table, &lists.hiding));
        let small = scene.and_then(|(table, lists)| Some((table, lists.small.as_ref()?)));
        let mut passes = vec![(hiding, &pictures.depth)];
        if small.is_some() {
            passes.push((small, &pictures.small_depth));
        }
        for (list, depth) in passes {
            let mut pass = start_hiding(ctx, depth, LoadOp::Clear(1.0));
            let Some((table, list)) = list else { continue };
            pass.set_bind_group(0, &groups.hide, &[]);
            table.draw(&mut pass, list, 1, self.material(), |o| {
                self.pipelines.hide(o, table.may_be_cut(o))
            });
        }
    }

    /// Draws the light of the solid bodies and of the sun.
    fn draw_light(
        &self,
        ctx: &mut NodeContext<'_>,
        scene: Scene<'_>,
        (groups, sun): (&Groups, Option<&BindGroup>),
        (pictures, has_over): (&Pictures, bool),
    ) {
        let mut pass = start_light(ctx, pictures, has_over);
        if let Some(sun) = sun {
            self.sun.draw(&mut pass, sun);
        }
        let Some((table, lists)) = scene else { return };
        pass.set_bind_group(0, &groups.glow, &[]);
        for (list, behind) in [(Some(&lists.shining), false), (lists.behind.as_ref(), true)] {
            let Some(list) = list else { continue };
            let pipeline = |object: &DrawObject| self.pipelines.glow(object, behind);
            table.draw(&mut pass, list, 1, self.material(), pipeline);
        }
    }

    /// Draws what is seen through, from the back to the front.
    fn draw_over(
        &self,
        ctx: &mut NodeContext<'_>,
        scene: Scene<'_>,
        (groups, sprites): (&Groups, Option<&(&SpriteFrame, SpriteGroups)>),
        pictures: &Pictures,
    ) -> Result<(), NodeError> {
        let pipelines = self.over.pipelines(ctx.device);
        let fronts = scene.and_then(|(table, lists)| Some((table, lists.fronts.as_ref()?)));
        if let Some((table, list)) = fronts.filter(|(_, list)| !list.is_empty()) {
            let mut pass = start_hiding(ctx, &pictures.depth, LoadOp::Load);
            pass.set_bind_group(0, &groups.front, &[]);
            table.draw(&mut pass, list, 1, self.material(), |o| pipelines.front(o));
        }
        let glow = sprites.map(|_| self.over.sprites(ctx.device, self.is_smoothed));
        let places = (&pictures.place_samples, &pictures.places);
        let mut pass = self
            .over
            .start(ctx, &pictures.samples, places, &pictures.depth);
        let bodies = scene.and_then(|(table, lists)| Some((table, lists.over.as_ref()?)));
        if let Some((table, list)) = bodies {
            pass.set_bind_group(0, &groups.glow, &[]);
            table.draw(&mut pass, list, 1, self.material(), |o| pipelines.body(o));
        }
        if let (Some(glow), Some((sprites, groups))) = (glow, sprites) {
            glow.draw(&mut pass, sprites, groups)?;
        }
        Ok(())
    }

    /// Writes what the shader of the sprites reads of this frame.
    fn write_sprites(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        (sprites, wide): (&SpriteFrame, &Wide),
        read: (&TextureView, &Buffer),
    ) -> Result<SpriteGroups, NodeError> {
        let camera = (
            wide.sprite_views(resources.camera_view),
            small_size(self.canvas),
        );
        let mut glow = self.over.sprites(ctx.device, self.is_smoothed);
        glow.write(ctx, resources, sprites, camera, read)
    }

    /// Writes what the shader reads of this frame, and binds it.
    fn write(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        glowing: &Glowing,
        (exposure, pictures): (&Buffer, &Pictures),
    ) -> Result<Groups, NodeError> {
        let rows = glowing.enlarged.len();
        if self.enlarged.size() < (rows * ROW) as u64 {
            self.enlarged = rows_buffer(ctx.device, rows.next_power_of_two());
        }
        let first = (glowing.rows.start * ROW) as u64;
        let bytes = bytemuck::cast_slice(&glowing.enlarged[glowing.rows.clone()]);
        ctx.queue.upload_buffer(&self.enlarged, first, bytes);
        let scene = resources.scene()?;
        let (camera, fog) = (&resources.view()?.camera, &scene.fog);
        // The air of a look counts for the glow of its bodies (REQ-RND-160).
        let looks = match &scene.looks {
            Some(looks) => &**looks,
            None => &*self.no_looks.get_or_insert_with(|| no_looks(ctx.device)),
        };
        let (rows, exposure) = (&self.enlarged, exposure.as_entire_binding());
        let read = |depth| {
            [
                self.wide_view_proj.as_entire_binding(),
                camera.as_entire_binding(),
                rows.as_entire_binding(),
                fog.as_entire_binding(),
                exposure.clone(),
                wgpu::BindingResource::TextureView(depth),
                wgpu::BindingResource::TextureView(&pictures.small_depth),
                looks.as_entire_binding(),
            ]
        };
        let mut group = |read: &[_]| self.pipelines.bind_group(ctx.bind_groups, read);
        Ok(Groups {
            glow: group(&read(&pictures.depth)),
            hide: group(&read(&pictures.depth)[..2]),
            front: group(&read(&pictures.small_depth)),
        })
    }
}

/// The groups 0 of glow_beside.wgsl in a frame.
struct Groups {
    glow: BindGroup,
    hide: BindGroup,
    /// As `glow`, for a pass that draws into the depth of what hides, and so cannot read it.
    front: BindGroup,
}

/// What glows in the band in a frame. `sprites` come with the highest exposure that it can have.
fn glowing(
    table: Option<&ObjectTable>,
    (sprites, exposure): (Option<&SpriteFrame>, f32),
    sun: Option<&SunDisc>,
    band: &Band,
) -> Glowing {
    let mut all = table.map_or_else(Glowing::default, |table| Glowing::of(table, band));
    if let Some(sprites) = sprites {
        all.add_sprites(sprites, exposure, band);
    }
    if let Some((middle, radius)) = sun.map(SunDisc::ball) {
        all.add_ball(middle, radius, band);
    }
    all
}

/// The highest factor that the exposure of a frame can have.
fn brightest(resources: &PassResources) -> f32 {
    match resources.settings.config.exposure {
        Exposure::Adapting(limits) => limits.highest.max(limits.lowest).exp2(),
        Exposure::Fixed => 1.0,
    }
}

/// The size of the small picture.
fn small_size(canvas: Canvas) -> (u32, u32) {
    let (width, height) = canvas.wide();
    ((width / SMALLER).max(1), (height / SMALLER).max(1))
}

/// A texture to draw into and to read.
pub(super) fn texture(
    device: &Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    samples: u32,
) -> TextureView {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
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

/// The table of looks of a scene without looks: every row is empty, and so without air.
fn no_looks(device: &Device) -> Buffer {
    device.make_buffer(&wgpu::BufferDescriptor {
        label: Some("Glow Beside No Looks Buffer"),
        size: std::mem::size_of::<LookRows>() as u64,
        usage: BufferUsages::UNIFORM,
        mapped_at_creation: false,
    })
}

fn rows_buffer(device: &Device, rows: usize) -> Buffer {
    device.make_buffer(&wgpu::BufferDescriptor {
        label: Some("Glow Beside Rows Buffer"),
        size: (rows * ROW) as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
