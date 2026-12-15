//! The component that puts a text on the screen (REQ-TEXT-005,
//! `docs/decisions/ADR-0019-screen-text.md`).

use glam::Vec4;
use serde::{Deserialize, Serialize};
use vibe_text::Align;

use super::TextOutline;

/// A text at a place on the screen.
///
/// The engine draws it over the finished picture, at the resolution of the display. Lengths
/// are in the units of the window size; the scale of the display multiplies them.
///
/// ```
/// use vibe_renderer::{ScreenPlace, TextLook, TextOnScreen};
///
/// let look = TextLook::new(32.0)
///     .with_color([1.0, 0.8, 0.2, 1.0])
///     .with_outline(1.5, [0.0, 0.0, 0.0, 1.0]);
/// let mut score = TextOnScreen::new("Score 0")
///     .with_look(look)
///     .at(ScreenPlace::TopRight, [-16.0, 16.0]);
/// // Later, while the game runs:
/// score.text = "Score 10".to_string();
/// score.visible = false;
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextOnScreen {
    /// The text. `\n` starts a new line.
    pub text: String,
    /// What the text looks like.
    pub look: TextLook,
    /// The place of the screen that the text is at. The same place of the box around the text
    /// is put there: at `TopRight`, the top right corner of the text is in the top right
    /// corner of the screen, and a longer text grows to the left.
    pub place: ScreenPlace,
    /// How far the text is moved from its place, to the right and down.
    pub offset: [f32; 2],
    /// Of two texts that overlap, the one with the higher order is in front. Texts of the
    /// same order are drawn in the same way in every frame, but which one is in front is not
    /// stated.
    pub order: i32,
    /// Whether the text is drawn. A text that is not drawn costs nothing.
    pub visible: bool,
}
vibe_core::component!(TextOnScreen);

/// What a text looks like.
///
/// The shadow, the outline and the glyphs are drawn over each other in this order, so a colour
/// that is partly transparent shows the ones behind it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextLook {
    /// The path of a font file, such as a `.ttf` file, read against the asset root. `None`
    /// for the font that comes with the engine. Of a file with several fonts, the first is
    /// used.
    ///
    /// A text whose font is still loading is not drawn yet. One whose font failed is drawn
    /// with the font that comes with the engine.
    pub font: Option<String>,
    /// The size of the font. A text with a size of zero or less is not drawn.
    pub size: f32,
    /// The colour, linear RGBA, as the colours of materials are. On the screen, exposure
    /// and tone mapping do not change it.
    pub color: [f32; 4],
    /// How the lines are placed in the width of the text: [`width`](Self::width), or that of
    /// the longest line without one.
    pub align: TextAlign,
    /// The width at which lines break, between words where it can. `None` for a text whose
    /// lines break only at `\n`; its width is that of its longest line.
    pub width: Option<f32>,
    /// A line around the glyphs, or none.
    pub outline: Option<TextOutline>,
    /// A shadow behind the glyphs and their outline, or none.
    pub shadow: Option<TextShadow>,
}

/// How the lines of a text are placed in its width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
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

impl From<TextAlign> for Align {
    fn from(align: TextAlign) -> Self {
        match align {
            TextAlign::Left => Self::Left,
            TextAlign::Center => Self::Center,
            TextAlign::Right => Self::Right,
            TextAlign::Justified => Self::Justified,
        }
    }
}

/// A copy of a text in another colour, behind it and moved to the right and down.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextShadow {
    /// How far the shadow reaches out to the right of the text, and as far below it.
    pub width: f32,
    /// The colour, linear RGBA.
    pub color: [f32; 4],
}

/// A corner, an edge or the centre of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenPlace {
    /// The top left corner.
    #[default]
    TopLeft,
    /// The middle of the top edge.
    Top,
    /// The top right corner.
    TopRight,
    /// The middle of the left edge.
    Left,
    /// The centre.
    Center,
    /// The middle of the right edge.
    Right,
    /// The bottom left corner.
    BottomLeft,
    /// The middle of the bottom edge.
    Bottom,
    /// The bottom right corner.
    BottomRight,
}

impl ScreenPlace {
    /// The place as parts of the width and the height, from the top left corner: `[0.5, 1.0]`
    /// for the middle of the bottom edge.
    #[must_use]
    pub fn fractions(self) -> [f32; 2] {
        match self {
            Self::TopLeft => [0.0, 0.0],
            Self::Top => [0.5, 0.0],
            Self::TopRight => [1.0, 0.0],
            Self::Left => [0.0, 0.5],
            Self::Center => [0.5, 0.5],
            Self::Right => [1.0, 0.5],
            Self::BottomLeft => [0.0, 1.0],
            Self::Bottom => [0.5, 1.0],
            Self::BottomRight => [1.0, 1.0],
        }
    }
}

impl Default for TextLook {
    /// White, 20 units high, in the font that comes with the engine.
    fn default() -> Self {
        Self {
            font: None,
            size: 20.0,
            color: [1.0; 4],
            align: TextAlign::default(),
            width: None,
            outline: None,
            shadow: None,
        }
    }
}

impl Default for TextOnScreen {
    fn default() -> Self {
        Self {
            text: String::new(),
            look: TextLook::default(),
            place: ScreenPlace::default(),
            offset: [0.0; 2],
            order: 0,
            visible: true,
        }
    }
}

impl TextOnScreen {
    /// A text in the top left corner of the screen, with the default [`TextLook`].
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Sets what the text looks like.
    #[must_use]
    pub fn with_look(mut self, look: TextLook) -> Self {
        self.look = look;
        self
    }

    /// Sets the place on the screen, and how far the text is moved from it to the right and
    /// down.
    #[must_use]
    pub fn at(mut self, place: ScreenPlace, offset: [f32; 2]) -> Self {
        self.place = place;
        self.offset = offset;
        self
    }

    /// Sets the order among texts that overlap.
    #[must_use]
    pub fn with_order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }
}

impl TextLook {
    /// White, in the font that comes with the engine, at a size.
    #[must_use]
    pub fn new(size: f32) -> Self {
        Self {
            size,
            ..Self::default()
        }
    }

    /// Sets the font, as the path of its file.
    #[must_use]
    pub fn with_font(mut self, path: impl Into<String>) -> Self {
        self.font = Some(path.into());
        self
    }

    /// Sets the colour.
    #[must_use]
    pub fn with_color(mut self, color: impl Into<Vec4>) -> Self {
        self.color = color.into().to_array();
        self
    }

    /// Sets how the lines are placed.
    #[must_use]
    pub fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Breaks lines at a width.
    #[must_use]
    pub fn with_width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Switches the outline on.
    #[must_use]
    pub fn with_outline(mut self, width: f32, color: impl Into<Vec4>) -> Self {
        let color = color.into().to_array();
        self.outline = Some(TextOutline { width, color });
        self
    }

    /// Switches the shadow on.
    #[must_use]
    pub fn with_shadow(mut self, width: f32, color: impl Into<Vec4>) -> Self {
        let color = color.into().to_array();
        self.shadow = Some(TextShadow { width, color });
        self
    }
}
