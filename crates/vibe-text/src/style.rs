//! The description of a text: its parts, their styles, and how the lines are formed.

use std::hash::{Hash, Hasher};

/// How the lines of a text are placed in its width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// Lines start at the left edge.
    #[default]
    Left,
    /// Lines are centred.
    Center,
    /// Lines end at the right edge.
    Right,
    /// Lines that were broken fill the whole width. The last line starts at the left edge.
    Justified,
}

/// The look of a part of a text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// The family of the font, or `None` for the built-in font.
    pub family: Option<String>,
    /// The size of the font in pixels.
    pub size: f32,
    /// The height of a line, as a multiple of [`Self::size`].
    pub line_height: f32,
    /// The weight of the font, from 100 (thin) to 900 (black). 400 is regular.
    pub weight: u16,
    /// Whether the italic style of the font is used.
    pub italic: bool,
    /// The colour of this part, in linear RGBA, or `None` for the colour the text is drawn
    /// with. Changing the colour of a drawn text does not need a new layout.
    pub color: Option<[f32; 4]>,
}

impl TextStyle {
    /// The built-in font at a size in pixels, regular, with lines 1.3 times as high.
    #[must_use]
    pub fn new(size: f32) -> Self {
        Self {
            family: None,
            size,
            line_height: 1.3,
            weight: 400,
            italic: false,
            color: None,
        }
    }

    /// The same style with a font family that the game has loaded.
    #[must_use]
    pub fn with_family(mut self, family: impl Into<String>) -> Self {
        self.family = Some(family.into());
        self
    }

    /// The same style with another weight.
    #[must_use]
    pub fn with_weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    /// The same style, italic.
    #[must_use]
    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    /// The same style with a colour of its own.
    #[must_use]
    pub fn with_color(mut self, color: [f32; 4]) -> Self {
        self.color = Some(color);
        self
    }
}

/// A text to lay out: one or more parts, each with a style, and the shape of its lines.
///
/// Two equal texts have the same layout, which is what [`crate::LayoutCache`] relies on.
/// Where a text is drawn is not part of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub(crate) spans: Vec<(String, TextStyle)>,
    pub(crate) width: Option<f32>,
    pub(crate) align: Align,
    pub(crate) max_lines: Option<usize>,
}

impl Text {
    /// A text of one part with one style. `\n` starts a new line.
    #[must_use]
    pub fn new(text: impl Into<String>, style: TextStyle) -> Self {
        Self {
            spans: vec![(text.into(), style)],
            width: None,
            align: Align::Left,
            max_lines: None,
        }
    }

    /// Adds a part with another style after the parts that are there.
    #[must_use]
    pub fn with_span(mut self, text: impl Into<String>, style: TextStyle) -> Self {
        self.spans.push((text.into(), style));
        self
    }

    /// Breaks lines that are wider than `width` pixels, between words where it can.
    #[must_use]
    pub fn with_width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Places the lines in the width. Without a width, the width is that of the widest line.
    #[must_use]
    pub fn with_align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Shows at most `lines` lines, and ends the last one with an ellipsis ("…") when the
    /// text goes on. Needs a width, see [`Self::with_width`].
    #[must_use]
    pub fn with_ellipsis(mut self, lines: usize) -> Self {
        self.max_lines = Some(lines.max(1));
        self
    }

    /// The parts of the text, in order.
    pub fn spans(&self) -> impl Iterator<Item = (&str, &TextStyle)> {
        self.spans
            .iter()
            .map(|(text, style)| (text.as_str(), style))
    }
}

impl Eq for Text {}

impl Hash for Text {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for (text, style) in &self.spans {
            text.hash(state);
            style.family.hash(state);
            hash_float(style.size, state);
            hash_float(style.line_height, state);
            style.weight.hash(state);
            style.italic.hash(state);
            for channel in style.color.into_iter().flatten() {
                hash_float(channel, state);
            }
        }
        if let Some(width) = self.width {
            hash_float(width, state);
        }
        self.align.hash(state);
        self.max_lines.hash(state);
    }
}

/// Hashes a number so that values that compare equal, 0.0 and -0.0, hash equal.
fn hash_float<H: Hasher>(value: f32, state: &mut H) {
    (value + 0.0).to_bits().hash(state);
}
