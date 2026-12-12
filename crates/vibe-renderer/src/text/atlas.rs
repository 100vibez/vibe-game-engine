//! Which glyph picture is where in the atlas, within a fixed amount of memory. Needs no GPU:
//! the pictures are handed to a function that uploads them.

use std::collections::{HashMap, HashSet};

use vibe_text::{Fonts, GlyphImage, GlyphKey};

use super::packer::ShelfPacker;

/// The most glyphs that are remembered, with those that have no picture, before the atlas
/// starts again. It keeps the memory of the map bounded too.
const MAX_ENTRIES: usize = 16 * 1024;

/// The place of a glyph picture in the atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) left: i32,
    pub(crate) top: i32,
}

/// What preparing the glyphs of a frame did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Prepared {
    pub(crate) rasterized: u64,
    pub(crate) dropped: u64,
    pub(crate) restarted: bool,
}

/// The glyphs in the atlas. When a glyph does not fit, the atlas starts again with only the
/// glyphs of the current frame. Glyphs of a frame that still do not fit are left out.
#[derive(Debug)]
pub(crate) struct AtlasMap {
    packer: ShelfPacker,
    slots: HashMap<GlyphKey, Option<Slot>>,
    /// Makes what the atlas holds of a glyph.
    make: fn(&mut Fonts, GlyphKey) -> Option<GlyphImage>,
}

impl AtlasMap {
    /// An atlas of the pictures of glyphs in their exact size.
    pub(crate) fn new(size: u32) -> Self {
        Self::of(size, Fonts::rasterize)
    }

    /// An atlas of the distance fields of glyphs.
    pub(crate) fn of_fields(size: u32) -> Self {
        Self::of(size, |fonts, key| {
            let field = fonts.field(key)?;
            Some(GlyphImage {
                width: field.width,
                height: field.height,
                left: field.left,
                top: field.top,
                coverage: field.distances,
            })
        })
    }

    fn of(size: u32, make: fn(&mut Fonts, GlyphKey) -> Option<GlyphImage>) -> Self {
        Self {
            packer: ShelfPacker::new(size),
            slots: HashMap::new(),
            make,
        }
    }

    /// Where a glyph's picture is. `None` for a glyph without a picture, or one left out.
    pub(crate) fn slot(&self, key: GlyphKey) -> Option<Slot> {
        self.slots.get(&key).copied().flatten()
    }

    /// Makes sure that the glyphs of a frame are in the atlas. `keys` has each glyph once.
    pub(crate) fn prepare(
        &mut self,
        fonts: &mut Fonts,
        keys: &[GlyphKey],
        upload: &mut dyn FnMut(&Slot, &GlyphImage),
    ) -> Prepared {
        let mut prepared = Prepared::default();
        if self.slots.len() > MAX_ENTRIES {
            self.restart(&mut prepared);
        }
        if !self.place(fonts, keys, upload, &mut prepared, true) {
            self.restart(&mut prepared);
            self.place(fonts, keys, upload, &mut prepared, false);
        }
        prepared
    }

    fn restart(&mut self, prepared: &mut Prepared) {
        self.packer.clear();
        self.slots.clear();
        prepared.restarted = true;
    }

    /// Places the glyphs that are not in the atlas yet. With `stop`, it gives up at the first
    /// glyph that does not fit and returns `false`; without, it leaves that glyph out.
    fn place(
        &mut self,
        fonts: &mut Fonts,
        keys: &[GlyphKey],
        upload: &mut dyn FnMut(&Slot, &GlyphImage),
        prepared: &mut Prepared,
        stop: bool,
    ) -> bool {
        debug_assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len());
        for key in keys {
            if self.slots.contains_key(key) {
                continue;
            }
            prepared.rasterized += 1;
            let Some(image) = (self.make)(fonts, *key) else {
                self.slots.insert(*key, None);
                continue;
            };
            let place = self.packer.allocate(image.width, image.height);
            if place.is_none() && stop {
                return false;
            }
            let Some([x, y]) = place else {
                prepared.dropped += 1;
                continue;
            };
            let slot = Slot {
                x,
                y,
                width: image.width,
                height: image.height,
                left: image.left,
                top: image.top,
            };
            upload(&slot, &image);
            self.slots.insert(*key, Some(slot));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_text::{Text, TextStyle};

    fn keys(fonts: &mut Fonts, text: &str, size: f32) -> Vec<GlyphKey> {
        let layout = fonts.layout(&Text::new(text, TextStyle::new(size)));
        let mut keys: Vec<GlyphKey> = layout.place([0.0, 0.0]).map(|glyph| glyph.key).collect();
        let mut seen = HashSet::new();
        keys.retain(|key| seen.insert(*key));
        keys
    }

    #[test]
    fn req_text_004_1_glyphs_of_the_last_frame_are_not_drawn_again() {
        let mut fonts = Fonts::new();
        let mut atlas = AtlasMap::new(256);
        let keys = keys(&mut fonts, "FPS 60.0", 20.0);
        let first = atlas.prepare(&mut fonts, &keys, &mut |_, _| {});
        assert_eq!(first.rasterized, keys.len() as u64);
        let mut uploads = 0;
        let second = atlas.prepare(&mut fonts, &keys, &mut |_, _| uploads += 1);
        assert_eq!((second, uploads), (Prepared::default(), 0));
    }

    #[test]
    fn req_text_004_4_always_new_characters_for_10000_frames_stay_in_the_atlas() {
        let mut fonts = Fonts::new();
        let mut atlas = AtlasMap::new(128);
        let characters: Vec<char> = ('!'..='~').chain('À'..='ÿ').collect();
        let mut restarts = 0;
        for frame in 0..10_000usize {
            let text: String = (0..6)
                .map(|i| characters[(frame * 7 + i * 13) % characters.len()])
                .collect();
            let size = 10.0 + (frame % 23) as f32;
            let keys = keys(&mut fonts, &text, size);
            let prepared = atlas.prepare(&mut fonts, &keys, &mut |slot, image| {
                assert!(slot.x + image.width <= 128 && slot.y + image.height <= 128);
            });
            assert_eq!(prepared.dropped, 0, "frame {frame}");
            restarts += u32::from(prepared.restarted);
            assert!(atlas.slots.len() <= MAX_ENTRIES + keys.len());
            for key in keys {
                fonts
                    .rasterize(key)
                    .map(|_| atlas.slot(key).expect("in the atlas"));
            }
        }
        assert!(restarts > 10, "the atlas never filled up: {restarts}");
    }

    #[test]
    fn req_text_004_5_more_glyphs_than_fit_are_left_out() {
        let mut fonts = Fonts::new();
        let mut atlas = AtlasMap::new(64);
        let keys = keys(&mut fonts, "ABCDEFGHIJKLMNOPQRSTUVWXYZ", 40.0);
        let prepared = atlas.prepare(&mut fonts, &keys, &mut |_, _| {});
        assert!(prepared.restarted);
        assert!(prepared.dropped > 0 && prepared.dropped < keys.len() as u64);
        let placed = keys
            .iter()
            .filter(|key| atlas.slot(**key).is_some())
            .count();
        assert_eq!(placed as u64 + prepared.dropped, keys.len() as u64);
    }
}
