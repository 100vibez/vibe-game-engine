//! Text on the screen and in the world, drawn from the layouts of `vibe-text`.
//!
//! Text in the world is in the module `world`. On the screen
//! (`docs/decisions/ADR-0004-text-rendering.md`, stages 1 and 2), glyphs are pictures of
//! their exact size, kept in one atlas of a fixed size, and drawn as one quad each, with an
//! optional outline. Glyphs that were drawn before are not drawn into the atlas again, and
//! the GPU objects are made once; the counters show both ([`TextCounters`]).

mod atlas;
mod component;
mod packer;
mod pipeline;
#[cfg(test)]
mod tests;
mod world;
mod world_component;

use std::collections::HashSet;
use std::ops::Range;

use serde::{Deserialize, Serialize};
use vibe_text::{Fonts, GlyphImage, GlyphKey, PlacedGlyph, TextLayout};

use self::atlas::{AtlasMap, Prepared, Slot};
use self::pipeline::{GlyphInstance, TextPipeline};
use crate::timing::TimedEncoder;
use crate::work::prelude::*;

pub(crate) use pipeline::WORLD_GLYPH_LAYOUT;

pub use component::{ScreenPlace, TextAlign, TextLook, TextOnScreen, TextShadow};
pub use world::{WorldText, WorldTextDraw, WorldTextFrame, WorldTextPlace};
pub use world_component::{TextFacing, TextInWorld, TextLight, TextUnits, MAX_WORLD_TEXT_OUTLINE};

/// The width and height of the atlas in pixels. With one byte per pixel it is the fixed
/// amount of memory for glyph pictures: 1 MiB.
pub const TEXT_ATLAS_SIZE: u32 = 1024;

/// The widest outline, in pixels. The shader looks at every pixel within the width, so the
/// cost of an outline grows with the square of its width.
pub const MAX_TEXT_OUTLINE: f32 = 8.0;

/// A line of another colour around the glyphs, so that the text can be read over any picture.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextOutline {
    /// The width: in pixels for a [`TextDraw`], and in the units of the window size for a
    /// [`TextLook`]. On the screen it is at most [`MAX_TEXT_OUTLINE`] pixels.
    pub width: f32,
    /// The colour, linear RGBA.
    pub color: [f32; 4],
}

/// A laid out text to draw, and where.
#[derive(Clone, Copy, Debug)]
pub struct TextDraw<'a> {
    /// The text.
    pub layout: &'a TextLayout,
    /// Where its top left corner is, in pixels from the top left corner of the target.
    pub position: [f32; 2],
    /// The colour of the parts that have none of their own, linear RGBA.
    pub color: [f32; 4],
    /// An outline, or none.
    pub outline: Option<TextOutline>,
}

/// What drawing text has cost, counted since the [`ScreenText`] was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextCounters {
    /// GPU objects made: pipeline, atlas, buffers and the like.
    pub gpu_objects_created: u64,
    /// Glyph pictures drawn on the CPU and put into the atlas.
    pub glyphs_rasterized: u64,
    /// Glyphs left out because more different glyphs were shown at once than the atlas holds.
    pub glyphs_left_out: u64,
    /// How often the atlas was emptied to make room.
    pub atlas_restarts: u64,
    /// Glyphs drawn in the last prepared frame.
    pub glyphs_drawn: u64,
}

/// Draws laid out texts on a render target.
///
/// Each frame: [`Self::prepare`] with all texts of the frame, then [`Self::render`] (or
/// [`Self::draw`] inside a render pass of one's own).
pub struct ScreenText {
    pipeline: TextPipeline,
    map: AtlasMap,
    instances: Option<wgpu::Buffer>,
    count: u32,
    /// The instances of each part, see [`Self::prepare_parts`].
    parts: Vec<Range<u32>>,
    counters: TextCounters,
    reported_full: bool,
}

impl ScreenText {
    /// Makes the GPU objects for drawing text on targets of `format`.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self::with_atlas_size(device, format, TEXT_ATLAS_SIZE)
    }

    /// The same with an atlas of another size, in pixels.
    #[must_use]
    pub fn with_atlas_size(device: &wgpu::Device, format: wgpu::TextureFormat, size: u32) -> Self {
        Self {
            pipeline: TextPipeline::new(device, format, size),
            map: AtlasMap::new(size),
            instances: None,
            count: 0,
            parts: Vec::new(),
            counters: TextCounters {
                gpu_objects_created: TextPipeline::OBJECTS,
                ..TextCounters::default()
            },
            reported_full: false,
        }
    }

    /// The counters.
    #[must_use]
    pub fn counters(&self) -> TextCounters {
        self.counters
    }

    /// Prepares the texts of a frame for a target of `target` pixels: puts their glyphs into
    /// the atlas and uploads where they are drawn.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut Fonts,
        target: [u32; 2],
        draws: &[TextDraw<'_>],
    ) {
        self.prepare_parts(device, queue, fonts, target, &[draws]);
    }

    /// The same for texts in parts. [`Self::draw_part`] draws one part, so that something
    /// else can be drawn between two parts in one render pass.
    pub fn prepare_parts(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut Fonts,
        target: [u32; 2],
        parts: &[&[TextDraw<'_>]],
    ) {
        let glyphs: Vec<Vec<(PlacedGlyph, TextDraw<'_>)>> = parts
            .iter()
            .map(|draws| draws.iter().flat_map(glyphs_of).collect())
            .collect();
        let every = glyphs.iter().flatten().map(|(glyph, _)| glyph.key);
        self.update_atlas(queue, fonts, every);

        self.parts.clear();
        let mut instances: Vec<GlyphInstance> = Vec::new();
        for part in &glyphs {
            let start = instances.len() as u32;
            let slot = |(glyph, draw): &(PlacedGlyph, TextDraw<'_>)| {
                Some(instance(glyph, draw, self.map.slot(glyph.key)?))
            };
            instances.extend(part.iter().filter_map(slot));
            self.parts.push(start..instances.len() as u32);
        }
        self.count = instances.len() as u32;
        self.counters.glyphs_drawn = u64::from(self.count);
        let screen = [target[0].max(1) as f32, target[1].max(1) as f32, 0.0, 0.0];
        queue.upload_buffer(&self.pipeline.screen, 0, bytemuck::bytes_of(&screen));
        if instances.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&instances);
        let buffer = self.instance_buffer(device, bytes.len() as u64);
        queue.upload_buffer(buffer, 0, bytes);
    }

    /// Draws the prepared texts in a render pass whose target has the format given to
    /// [`Self::new`].
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(instances) = &self.instances else {
            return;
        };
        if self.count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline.pipeline);
        pass.set_bind_group(0, &self.pipeline.bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.draw_counted(0..6, 0..self.count);
    }

    /// Draws one part of the texts given to [`Self::prepare_parts`]. A part that was not
    /// prepared draws nothing.
    pub fn draw_part(&self, pass: &mut wgpu::RenderPass<'_>, part: usize) {
        let (Some(instances), Some(range)) = (&self.instances, self.parts.get(part)) else {
            return;
        };
        if range.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline.pipeline);
        pass.set_bind_group(0, &self.pipeline.bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.draw_counted(0..6, range.clone());
    }

    /// Draws the prepared texts over what `target` shows, in a render pass of their own.
    pub fn render(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Screen Text Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.draw(&mut pass);
    }

    fn update_atlas(
        &mut self,
        queue: &wgpu::Queue,
        fonts: &mut Fonts,
        keys: impl Iterator<Item = GlyphKey>,
    ) {
        let atlas = (&mut self.map, &self.pipeline.atlas);
        let prepared = fill_atlas(queue, fonts, atlas, keys, &mut self.reported_full);
        self.counters.glyphs_rasterized += prepared.rasterized;
        self.counters.glyphs_left_out += prepared.dropped;
        self.counters.atlas_restarts += u64::from(prepared.restarted);
    }

    /// The buffer of glyph instances, made larger when it is too small.
    fn instance_buffer(&mut self, device: &wgpu::Device, bytes: u64) -> &wgpu::Buffer {
        let too_small = self.instances.as_ref().is_none_or(|b| b.size() < bytes);
        if too_small {
            self.counters.gpu_objects_created += 1;
            self.instances = Some(device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Screen Text Glyphs"),
                size: bytes.next_power_of_two().max(4096),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        self.instances.as_ref().expect("made above")
    }
}

/// The glyphs of a text where they are drawn, each with its text.
fn glyphs_of<'a>(draw: &TextDraw<'a>) -> impl Iterator<Item = (PlacedGlyph, TextDraw<'a>)> + 'a {
    let draw = *draw;
    let layout: &'a TextLayout = draw.layout;
    layout.place(draw.position).map(move |glyph| (glyph, draw))
}

fn instance(glyph: &PlacedGlyph, draw: &TextDraw<'_>, slot: Slot) -> GlyphInstance {
    let place = [(glyph.x + slot.left) as f32, (glyph.y - slot.top) as f32];
    GlyphInstance::new(glyph.color, draw, slot, place, MAX_TEXT_OUTLINE)
}

/// Puts the glyphs with these keys into an atlas, if they are not in it. Those that do not fit
/// are left out, and the first time that happens is written to the log.
fn fill_atlas(
    queue: &wgpu::Queue,
    fonts: &mut Fonts,
    (map, atlas): (&mut AtlasMap, &wgpu::Texture),
    keys: impl Iterator<Item = GlyphKey>,
    reported_full: &mut bool,
) -> Prepared {
    let mut seen = HashSet::new();
    let keys: Vec<GlyphKey> = keys.filter(|key| seen.insert(*key)).collect();
    let mut upload = |slot: &Slot, image: &GlyphImage| upload_glyph(queue, atlas, slot, image);
    let prepared = map.prepare(fonts, &keys, &mut upload);
    if prepared.dropped > 0 && !*reported_full {
        *reported_full = true;
        log::warn!(
            "Text: more different glyphs are shown at once than the atlas of {0}x{0} \
             pixels holds; {1} were left out",
            atlas.width(),
            prepared.dropped
        );
    }
    prepared
}

fn upload_glyph(queue: &wgpu::Queue, atlas: &wgpu::Texture, slot: &Slot, image: &GlyphImage) {
    queue.upload_texture(
        wgpu::TexelCopyTextureInfo {
            texture: atlas,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: slot.x,
                y: slot.y,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        &image.coverage,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(image.width),
            rows_per_image: Some(image.height),
        },
        wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        },
    );
}
