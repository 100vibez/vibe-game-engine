//! Distance fields of single glyphs, for drawing a glyph at any size.

use cosmic_text::{CacheKey, CacheKeyFlags, SubpixelBin};

use crate::{Fonts, GlyphImage, GlyphKey};

/// The size of the font that a [`GlyphField`] is made for, in texels.
///
/// Measured with the 94 ASCII characters and some others of the built-in font and of Inter, against
/// pictures of 1024 pixels: the edge is off by 1.3 and 1.7 of these pixels on average at 32, by
/// 0.5 and 0.6 at 64, and by 0.4 at 96, which takes three times as long to make. Corners are
/// rounded by a part of a texel.
pub const FIELD_SIZE: f32 = 64.0;

/// How far around a glyph, and into it, its [`GlyphField`] knows the distance, in texels.
pub const FIELD_REACH: f32 = 12.0;

/// How many pixels the picture has for a texel of the field, in each direction.
const DETAIL: i32 = 2;

/// How far each texel around a glyph is from the edge of the glyph, for a font of the size
/// [`FIELD_SIZE`].
///
/// A picture of a glyph is sharp at one size. From the distances, a shader finds the edge at
/// every size, and an outline of any width up to [`FIELD_REACH`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphField {
    /// The width in texels.
    pub width: u32,
    /// The height in texels.
    pub height: u32,
    /// How far the left edge of the field is right of the glyph's point, see
    /// [`crate::FreeGlyph`].
    pub left: i32,
    /// How far the top edge of the field is above the glyph's point.
    pub top: i32,
    /// The distances, one byte for each texel, row by row from the top: 0 for
    /// [`FIELD_REACH`] or more outside of the glyph, 255 for as much inside of it.
    pub distances: Vec<u8>,
}

impl Fonts {
    /// Makes the distance field of a glyph. Returns `None` for a glyph that covers nothing,
    /// such as a space.
    ///
    /// The size and the place within a pixel that the key names do not matter. Nothing is
    /// kept, as with [`Self::rasterize`].
    pub fn field(&mut self, key: GlyphKey) -> Option<GlyphField> {
        self.field_of(key, FIELD_SIZE, FIELD_REACH)
    }

    fn field_of(&mut self, key: GlyphKey, size: f32, reach: f32) -> Option<GlyphField> {
        let large = CacheKey {
            font_size_bits: (size * DETAIL as f32).to_bits(),
            x_bin: SubpixelBin::Zero,
            y_bin: SubpixelBin::Zero,
            // Hinting moves edges to whole pixels of one size.
            flags: key.0.flags | CacheKeyFlags::DISABLE_HINTING,
            ..key.0
        };
        let picture = self.rasterize(GlyphKey(large))?;
        Some(field_of(&picture, reach))
    }
}

/// A point in pixels of the picture, from the top left corner of the field.
type Point = [f32; 2];

fn field_of(picture: &GlyphImage, reach: f32) -> GlyphField {
    let margin = reach.ceil() as i32;
    let (right, bottom) = (
        picture.left + picture.width as i32,
        picture.height as i32 - picture.top,
    );
    let left = picture.left.div_euclid(DETAIL) - margin;
    let top = (-picture.top).div_euclid(DETAIL) - margin;
    let width = -(-right).div_euclid(DETAIL) + margin - left;
    let height = -(-bottom).div_euclid(DETAIL) + margin - top;
    let coverage = |x: i32, y: i32| {
        let (x, y) = (
            x + left * DETAIL - picture.left,
            y + top * DETAIL + picture.top,
        );
        let inside = x >= 0 && y >= 0 && x < picture.width as i32 && y < picture.height as i32;
        match inside {
            true => picture.coverage[(y * picture.width as i32 + x) as usize],
            false => 0,
        }
    };

    let mut nearest = Nearest::new(width, height, reach);
    for y in 0..height * DETAIL - 1 {
        for x in 0..width * DETAIL - 1 {
            let corners = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| coverage(x + i, y + j));
            edges_in([x as f32 + 0.5, y as f32 + 0.5], corners, |a, b| {
                nearest.add(a, b);
            });
        }
    }
    let distances = nearest.squares.iter().enumerate().map(|(index, square)| {
        let (x, y) = (index as i32 % width, index as i32 / width);
        // The middle of the texel is the corner that four pixels share.
        let corner = [(0, 0), (1, 0), (1, 1), (0, 1)]
            .map(|(i, j)| i32::from(coverage(x * DETAIL + i, y * DETAIL + j)));
        let is_inside = corner.iter().sum::<i32>() > 2 * 255;
        let distance = square.sqrt() / DETAIL as f32;
        let signed = if is_inside { distance } else { -distance };
        ((signed / reach * 0.5 + 0.5) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    });
    GlyphField {
        width: width as u32,
        height: height as u32,
        left,
        top: -top,
        distances: distances.collect(),
    }
}

/// Finds the edge of a glyph between the middles of four pixels, where half of a pixel is
/// covered: one line, or two when only opposite corners are inside. `corners` goes around the
/// square from its top left corner, which is at `at`.
fn edges_in(at: Point, corners: [u8; 4], mut each: impl FnMut(Point, Point)) {
    const HALF: f32 = 127.5;
    const AROUND: [Point; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let value = corners.map(f32::from);
    let mut crossings = [[0.0; 2]; 4];
    let mut count = 0;
    for side in 0..4 {
        let next = (side + 1) % 4;
        if (value[side] > HALF) == (value[next] > HALF) {
            continue;
        }
        let part = (HALF - value[side]) / (value[next] - value[side]);
        let along = |axis: usize| {
            at[axis] + AROUND[side][axis] + part * (AROUND[next][axis] - AROUND[side][axis])
        };
        crossings[count] = [along(0), along(1)];
        count += 1;
    }
    for pair in crossings[..count].chunks_exact(2) {
        each(pair[0], pair[1]);
    }
}

/// For each texel, the square of the distance to the nearest edge so far, in pixels.
struct Nearest {
    width: i32,
    height: i32,
    reach: f32,
    squares: Vec<f32>,
}

impl Nearest {
    fn new(width: i32, height: i32, reach: f32) -> Self {
        let reach = reach * DETAIL as f32;
        Self {
            width,
            height,
            reach,
            squares: vec![reach * reach; (width * height) as usize],
        }
    }

    /// Adds an edge, for the texels that it is in reach of.
    fn add(&mut self, a: Point, b: Point) {
        let range = |axis: usize, size: i32| {
            let texel = |place: f32| (place / DETAIL as f32 - 0.5) as i32;
            let first = texel(a[axis].min(b[axis]) - self.reach).max(0);
            let last = texel(a[axis].max(b[axis]) + self.reach) + 1;
            first..last.min(size - 1) + 1
        };
        let along = [b[0] - a[0], b[1] - a[1]];
        let length = (along[0] * along[0] + along[1] * along[1]).max(1e-12);
        let columns = range(0, self.width);
        for y in range(1, self.height) {
            let py = (y * DETAIL + DETAIL / 2) as f32 - a[1];
            let row = (y * self.width) as usize;
            for x in columns.clone() {
                let px = (x * DETAIL + DETAIL / 2) as f32 - a[0];
                let part = ((px * along[0] + py * along[1]) / length).clamp(0.0, 1.0);
                let (dx, dy) = (px - part * along[0], py - part * along[1]);
                let nearest = &mut self.squares[row + x as usize];
                *nearest = nearest.min(dx * dx + dy * dy);
            }
        }
    }
}

#[cfg(test)]
mod tests;
