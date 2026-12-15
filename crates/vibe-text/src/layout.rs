//! Arranging the characters of a text, and the result.

use cosmic_text::{
    fontdb, Attrs, Buffer, CacheKey, Ellipsize, EllipsizeHeightLimit, Family, FontSystem,
    LayoutGlyph, Metrics, Shaping, Style, Weight, Wrap,
};

use crate::field::FIELD_SIZE;
use crate::{Align, Fonts, Text, TextReport, TextStyle, BUILTIN_FAMILY};

/// Names one glyph of one font at one size and sub-pixel offset: the key of its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphKey(pub(crate) CacheKey);

/// A glyph of a laid out text at its place on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    /// Which picture to draw, see [`Fonts::rasterize`].
    pub key: GlyphKey,
    /// The point on the baseline where the glyph starts, in whole pixels. The picture is
    /// placed relative to it, see [`crate::GlyphImage`].
    pub x: i32,
    /// See [`Self::x`].
    pub y: i32,
    /// The colour of the glyph's part of the text, if it has one of its own.
    pub color: Option<[f32; 4]>,
}

/// A glyph of a laid out text at its exact place, for a text that is drawn at any size and not
/// on the pixels of a screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeGlyph {
    /// Which distance field to draw, see [`Fonts::field`]. A glyph has the same key at every
    /// place and in every size.
    pub key: GlyphKey,
    /// The point on the baseline where the glyph starts, in pixels of the layout from the top
    /// left corner of the text. The field is placed relative to it, see [`crate::GlyphField`].
    pub x: f32,
    /// See [`Self::x`].
    pub y: f32,
    /// The colour of the glyph's part of the text, if it has one of its own.
    pub color: Option<[f32; 4]>,
}

/// One line of a laid out text, in pixels from the top left corner of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineBox {
    /// Where the first glyph starts.
    pub x: f32,
    /// The top of the line.
    pub y: f32,
    /// The width of the glyphs of the line.
    pub width: f32,
    /// The height of the line.
    pub height: f32,
}

/// A text that has been laid out: its size and its glyphs, in pixels from its top left
/// corner. It stays valid until the text changes, and can be drawn at any place.
#[derive(Clone, Debug)]
pub struct TextLayout {
    glyphs: Vec<(LayoutGlyph, f32)>,
    colors: Vec<Option<[f32; 4]>>,
    lines: Vec<LineBox>,
    width: f32,
    height: f32,
}

impl TextLayout {
    /// The width and height of the text in pixels: the widest line, or the width it was
    /// given, and the height of all lines. This is the size that is drawn.
    #[must_use]
    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    /// The lines, from the top.
    #[must_use]
    pub fn lines(&self) -> &[LineBox] {
        &self.lines
    }

    /// The number of glyphs.
    #[must_use]
    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    /// The glyphs of the text at their exact places, from its top left corner.
    pub fn glyphs(&self) -> impl Iterator<Item = FreeGlyph> + '_ {
        self.glyphs.iter().map(|(glyph, line_y)| {
            let size = glyph.font_size;
            let (flags, weight) = (glyph.cache_key_flags, glyph.font_weight);
            let id = (glyph.font_id, glyph.glyph_id);
            let (key, ..) = CacheKey::new(id.0, id.1, FIELD_SIZE, (0.0, 0.0), weight, flags);
            FreeGlyph {
                key: GlyphKey(key),
                x: glyph.x + size * glyph.x_offset,
                y: line_y + glyph.y - size * glyph.y_offset,
                color: self.colors.get(glyph.metadata).copied().flatten(),
            }
        })
    }

    /// The glyphs of the text when its top left corner is at `origin`, in pixels.
    pub fn place(&self, origin: [f32; 2]) -> impl Iterator<Item = PlacedGlyph> + '_ {
        self.glyphs.iter().map(move |(glyph, line_y)| {
            let physical = glyph.physical((origin[0], origin[1]), 1.0);
            PlacedGlyph {
                key: GlyphKey(physical.cache_key),
                x: physical.x,
                y: physical.y + line_y.round() as i32,
                color: self.colors.get(glyph.metadata).copied().flatten(),
            }
        })
    }
}

impl Fonts {
    /// Lays out a text: shapes it, breaks it into lines and places its glyphs.
    ///
    /// Families that no font has, and characters that no font has, are reported once each
    /// (see [`TextReport`]).
    pub fn layout(&mut self, text: &Text) -> TextLayout {
        self.check_families(text);
        let default_style = text
            .spans
            .first()
            .map_or_else(|| TextStyle::new(16.0), |(_, style)| style.clone());
        let spans: Vec<Attrs<'_>> = text
            .spans
            .iter()
            .enumerate()
            .map(|(i, (_, style))| nearest_face(&mut self.system, attrs(style, i)))
            .collect();
        let default_attrs = nearest_face(&mut self.system, attrs(&default_style, 0));
        let mut buffer = Buffer::new_empty(metrics(&default_style));
        {
            let mut buffer = buffer.borrow_with(&mut self.system);
            buffer.set_wrap(text.width.map_or(Wrap::None, |_| Wrap::WordOrGlyph));
            if let Some(lines) = text.max_lines {
                buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(lines)));
            }
            buffer.set_size(text.width, None);
            let parts = text.spans.iter().map(|(part, _)| part.as_str());
            buffer.set_rich_text(
                parts.zip(spans),
                &default_attrs,
                Shaping::Advanced,
                Some(align(text.align)),
            );
            buffer.shape_until_scroll(false);
        }
        let (layout, missing) = collect(&buffer, text);
        for character in missing {
            self.report(TextReport::MissingCharacter(character));
        }
        layout
    }

    fn check_families(&mut self, text: &Text) {
        let families = text
            .spans
            .iter()
            .filter_map(|(_, style)| style.family.as_ref());
        let missing: Vec<String> = families
            .filter(|family| !self.has_family(family))
            .cloned()
            .collect();
        for family in missing {
            self.report(TextReport::FamilyNotFound(family));
        }
    }
}

/// Takes the glyphs and lines out of a shaped buffer, and the characters that no font has.
fn collect(buffer: &Buffer, text: &Text) -> (TextLayout, Vec<char>) {
    let mut glyphs = Vec::new();
    let mut lines = Vec::new();
    let mut missing = Vec::new();
    let widest = buffer.layout_runs().map(|run| run.line_w);
    let widest = widest.fold(0.0, f32::max);
    for run in buffer.layout_runs() {
        // Without a width, cosmic-text has no room to align a line in.
        let shift = match text.width {
            Some(_) => 0.0,
            None => (widest - run.line_w) * room_before(text.align),
        };
        let x = run.glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
        lines.push(LineBox {
            x: if x.is_finite() { x } else { 0.0 } + shift,
            y: run.line_top,
            width: run.line_w,
            height: run.line_height,
        });
        for glyph in run.glyphs {
            if glyph.glyph_id == 0 {
                let characters = run.text.get(glyph.start..glyph.end).unwrap_or_default();
                missing.extend(characters.chars().filter(|c| !c.is_whitespace()));
            }
            let mut glyph = glyph.clone();
            glyph.x += shift;
            glyphs.push((glyph, run.line_y));
        }
    }
    let height = lines.last().map_or(0.0, |line| line.y + line.height);
    let layout = TextLayout {
        glyphs,
        colors: text.spans.iter().map(|(_, style)| style.color).collect(),
        lines,
        width: text.width.unwrap_or(widest),
        height,
    };
    (layout, missing)
}

fn metrics(style: &TextStyle) -> Metrics {
    Metrics::new(style.size, style.size * style.line_height)
}

fn attrs(style: &TextStyle, span: usize) -> Attrs<'_> {
    let family = style.family.as_deref().unwrap_or(BUILTIN_FAMILY);
    Attrs::new()
        .family(Family::Name(family))
        .weight(Weight(style.weight))
        .style(if style.italic {
            Style::Italic
        } else {
            Style::Normal
        })
        .metrics(metrics(style))
        .metadata(span)
}

/// `attrs` with the weight of the face of its family that is drawn: the face it asks for
/// when the family has it, otherwise the nearest one, chosen as CSS chooses (REQ-TEXT-001,
/// criterion 3). cosmic-text takes a face of the family only when its weight is the one
/// asked for, or within the range of a variable font, and would otherwise draw the text with
/// another family. The style stays as asked: cosmic-text slants an upright face itself when
/// the family has no italic one.
fn nearest_face<'a>(system: &mut FontSystem, attrs: Attrs<'a>) -> Attrs<'a> {
    let query = fontdb::Query {
        families: &[attrs.family],
        weight: attrs.weight,
        stretch: attrs.stretch,
        style: attrs.style,
    };
    let database = system.db();
    let Some(face) = database.query(&query).and_then(|id| database.face(id)) else {
        return attrs;
    };
    let (id, weight) = (face.id, face.weight);
    if weight == attrs.weight || has_weight(system, id, attrs.weight) {
        return attrs;
    }
    attrs.weight(weight)
}

/// Whether the face `id` is a variable font whose weight axis holds `weight`.
fn has_weight(system: &mut FontSystem, id: fontdb::ID, weight: Weight) -> bool {
    const WEIGHT_AXIS: u32 = u32::from_be_bytes(*b"wght");
    let Some(font) = system.get_font(id, weight) else {
        return false;
    };
    let swash = font.as_swash();
    let mut axes = swash.variations();
    let value = f32::from(weight.0);
    axes.any(|axis| {
        axis.tag() == WEIGHT_AXIS && (axis.min_value()..=axis.max_value()).contains(&value)
    })
}

/// The part of the free room of a line that is before it, for a line that was not broken.
fn room_before(align: Align) -> f32 {
    match align {
        Align::Left | Align::Justified => 0.0,
        Align::Center => 0.5,
        Align::Right => 1.0,
    }
}

fn align(align: Align) -> cosmic_text::Align {
    match align {
        Align::Left => cosmic_text::Align::Left,
        Align::Center => cosmic_text::Align::Center,
        Align::Right => cosmic_text::Align::Right,
        Align::Justified => cosmic_text::Align::Justified,
    }
}
