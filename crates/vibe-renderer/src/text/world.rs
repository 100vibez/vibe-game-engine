//! Texts in the 3D world on the GPU: their glyphs as distance fields, and where they are.
//!
//! [`WorldTextPass`](crate::pass::WorldTextPass) draws them.

use std::ops::Range;
use std::sync::Arc;

use glam::Mat4;
use vibe_text::{Fonts, FreeGlyph, FIELD_SIZE};

use super::atlas::AtlasMap;
use super::pipeline::{atlas_texture, GlyphInstance};
use super::{fill_atlas, TextDraw, MAX_WORLD_TEXT_OUTLINE};
use crate::work::prelude::*;

/// The width and height of the atlas of distance fields, in texels. With one byte for each it
/// takes 4 MiB, and holds about a thousand different characters.
const FIELD_ATLAS_SIZE: u32 = 2048;

/// A text in the world to draw. Its lengths are in texels of a distance field
/// ([`FIELD_SIZE`] for the size of the font), to the right and down.
#[derive(Clone, Debug)]
pub struct WorldTextDraw<'a> {
    /// What it is drawn as, from the back to the front: shadow, outline and glyphs.
    pub layers: Vec<TextDraw<'a>>,
    /// Whether the scene lights it. Otherwise it shines on its own.
    pub lit: bool,
}

/// Where a text of the world is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldTextPlace {
    /// From the lengths of [`WorldTextDraw`] to the world.
    pub to_world: Mat4,
    /// The same in the frame before, for temporal anti-aliasing.
    pub before: Mat4,
    /// The strength of a text that shines on its own.
    pub strength: f32,
    /// Whether solid objects in front of it hide it.
    pub hidden_by_objects: bool,
}

/// [`WorldTextPlace`] as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PlaceRow {
    to_world: [[f32; 4]; 4],
    before: [[f32; 4]; 4],
    /// Strength (x), and 1 for a text that objects do not hide (y).
    params: [f32; 4],
}

/// Glyphs that are drawn with one draw call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) glyphs: Range<u32>,
    pub(crate) lit: bool,
}

/// The texts of a frame on the GPU, as the pass draws them.
#[derive(Clone, Debug)]
pub struct WorldTextFrame {
    pub(crate) fields: wgpu::TextureView,
    pub(crate) places: wgpu::Buffer,
    pub(crate) glyphs: wgpu::Buffer,
    pub(crate) runs: Arc<[Run]>,
}

/// Puts texts of the 3D world on the GPU.
///
/// When the texts or their order change, [`Self::set_texts`] gets all of them, from the back
/// to the front. In every frame, [`Self::place`] gets where they are.
pub struct WorldText {
    map: AtlasMap,
    atlas: wgpu::Texture,
    fields: wgpu::TextureView,
    places: KeptBuffer,
    glyphs: KeptBuffer,
    runs: Arc<[Run]>,
    reported_full: bool,
}

impl WorldText {
    /// Makes the atlas of distance fields.
    #[must_use]
    pub fn new(device: &wgpu::Device) -> Self {
        let atlas = atlas_texture(device, "World Text Atlas", FIELD_ATLAS_SIZE);
        let fields = atlas.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            map: AtlasMap::of_fields(FIELD_ATLAS_SIZE),
            atlas,
            fields,
            places: KeptBuffer::new("World Text Places", wgpu::BufferUsages::STORAGE),
            glyphs: KeptBuffer::new("World Text Glyphs", wgpu::BufferUsages::VERTEX),
            runs: Arc::default(),
            reported_full: false,
        }
    }

    /// Takes the texts that are drawn from now on, from the back to the front, in place of
    /// those before: puts their glyphs into the atlas and uploads them.
    pub fn set_texts(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fonts: &mut Fonts,
        texts: &[WorldTextDraw<'_>],
    ) {
        let layers = texts.iter().flat_map(|text| &text.layers);
        let keys = layers.flat_map(|layer| layer.layout.glyphs().map(|glyph| glyph.key));
        let atlas = (&mut self.map, &self.atlas);
        fill_atlas(queue, fonts, atlas, keys, &mut self.reported_full);

        let mut glyphs: Vec<GlyphInstance> = Vec::new();
        let mut runs: Vec<Run> = Vec::new();
        for (row, text) in texts.iter().enumerate() {
            let first = glyphs.len() as u32;
            for layer in &text.layers {
                let drawn = layer.layout.glyphs();
                glyphs.extend(drawn.filter_map(|glyph| self.instance(&glyph, layer, row as u32)));
            }
            let end = glyphs.len() as u32;
            match runs.last_mut() {
                Some(run) if run.lit == text.lit => run.glyphs.end = end,
                _ => runs.push(Run {
                    glyphs: first..end,
                    lit: text.lit,
                }),
            }
        }
        runs.retain(|run| !run.glyphs.is_empty());
        self.runs = runs.into();
        let glyphs = bytemuck::cast_slice(&glyphs);
        self.glyphs.write(device, queue, glyphs);
    }

    /// Puts the texts at their places in a frame, one for each text of [`Self::set_texts`], and
    /// returns what the pass draws. `None` before the first text that has a glyph.
    pub fn place(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        places: &[WorldTextPlace],
    ) -> Option<WorldTextFrame> {
        let rows: Vec<PlaceRow> = places.iter().map(row_of).collect();
        self.places
            .write(device, queue, bytemuck::cast_slice(&rows));
        Some(WorldTextFrame {
            fields: self.fields.clone(),
            places: self.places.buffer.clone()?,
            glyphs: self.glyphs.buffer.clone()?,
            runs: Arc::clone(&self.runs),
        })
    }

    fn instance(&self, glyph: &FreeGlyph, draw: &TextDraw<'_>, row: u32) -> Option<GlyphInstance> {
        let slot = self.map.slot(glyph.key)?;
        let place = [
            draw.position[0] + glyph.x + slot.left as f32,
            draw.position[1] + glyph.y - slot.top as f32,
        ];
        let widest = MAX_WORLD_TEXT_OUTLINE * FIELD_SIZE;
        Some(GlyphInstance::new(glyph.color, draw, slot, place, widest).of_text(row))
    }
}

fn row_of(place: &WorldTextPlace) -> PlaceRow {
    let in_front = if place.hidden_by_objects { 0.0 } else { 1.0 };
    PlaceRow {
        to_world: place.to_world.to_cols_array_2d(),
        before: place.before.to_cols_array_2d(),
        params: [place.strength, in_front, 0.0, 0.0],
    }
}

/// The size of a new buffer in bytes, if its contents need no more: room for 256 glyphs, or the
/// places of 113 texts.
const SMALLEST_BUFFER: u64 = 16 * 1024;

/// A buffer that is made larger when its contents need it, and written only when they change.
struct KeptBuffer {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: Option<wgpu::Buffer>,
    written: Vec<u8>,
}

impl KeptBuffer {
    fn new(label: &'static str, usage: wgpu::BufferUsages) -> Self {
        Self {
            label,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            buffer: None,
            written: Vec::new(),
        }
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) {
        if data.is_empty() || self.written == data {
            return;
        }
        let size = data.len() as u64;
        let buffer = match self.buffer.take() {
            Some(buffer) if buffer.size() >= size => buffer,
            _ => device.make_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: size.next_power_of_two().max(SMALLEST_BUFFER),
                usage: self.usage,
                mapped_at_creation: false,
            }),
        };
        queue.upload_buffer(&buffer, 0, data);
        self.buffer = Some(buffer);
        self.written.clear();
        self.written.extend_from_slice(data);
    }
}
