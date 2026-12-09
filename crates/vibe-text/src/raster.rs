//! Pictures of single glyphs.

use cosmic_text::SwashContent;

use crate::{Fonts, GlyphKey};

/// The picture of a glyph: how much of each pixel it covers, from 0 to 255.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphImage {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// How far the left edge is right of the glyph's point, see [`crate::PlacedGlyph`].
    pub left: i32,
    /// How far the top edge is above the glyph's point.
    pub top: i32,
    /// The coverage, one byte per pixel, row by row from the top.
    pub coverage: Vec<u8>,
}

impl Fonts {
    /// Draws the picture of a glyph. Returns `None` for a glyph that covers nothing, such
    /// as a space.
    ///
    /// Nothing is kept: the caller keeps the pictures it needs, within its own limit.
    /// Colour glyphs, such as emoji, become their coverage only.
    pub fn rasterize(&mut self, key: GlyphKey) -> Option<GlyphImage> {
        let image = self.scaler.get_image_uncached(&mut self.system, key.0)?;
        let placement = image.placement;
        if placement.width == 0 || placement.height == 0 {
            return None;
        }
        let coverage = match image.content {
            SwashContent::Mask => image.data,
            SwashContent::Color => image
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel[3])
                .collect(),
            SwashContent::SubpixelMask => image
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel[0].max(pixel[1]).max(pixel[2]))
                .collect(),
        };
        Some(GlyphImage {
            width: placement.width,
            height: placement.height,
            left: placement.left,
            top: placement.top,
            coverage,
        })
    }
}
