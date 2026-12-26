//! What a menu looks like (REQ-UI-006).

use serde::{Deserialize, Serialize};
use vibe_renderer::{TextAlign, TextLook};

/// What a menu looks like: its font, colours and sizes.
///
/// Lengths are in the units of the window size; the scale of the display multiplies them,
/// as it does for [`TextOnScreen`](vibe_renderer::TextOnScreen). Colours are linear RGBA.
///
/// ```
/// use vibe_engine::ui::{BoxLook, MenuLook};
///
/// let mut look = MenuLook::default();
/// look.text = look.text.with_font("fonts/title.ttf");
/// look.button = [320.0, 64.0];
/// look.focused = BoxLook::new([0.9, 0.6, 0.1, 1.0]).with_text_color([0.0, 0.0, 0.0, 1.0]);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuLook {
    /// The text of the buttons and labels: font, size, colour, outline and shadow. The width
    /// is not used. A text is centred in its button or row as a whole; the alignment places
    /// the lines of a text of several lines, also of one that the engine broke, inside it.
    pub text: TextLook,
    /// The size of the font of a label, such as a title.
    pub label_size: f32,
    /// The width and the height of a button. A row of the menu is as wide as this, or as the
    /// widest text of the menu if that is wider.
    pub button: [f32; 2],
    /// The largest width of a row, as a share of the width of the screen, from 0 to 1. A text
    /// that is wider is broken into lines of that width. A button of the look that is wider
    /// keeps its width.
    pub widest_row: f32,
    /// The space between two items.
    pub gap: f32,
    /// The space between the items and the edge of the panel.
    pub padding: f32,
    /// The panel behind the items. A colour with an alpha of zero and no border shows none.
    pub panel: BoxLook,
    /// A button that has neither the focus nor is pressed.
    pub normal: BoxLook,
    /// The button that has the focus.
    pub focused: BoxLook,
    /// The button that is held down with the mouse.
    pub pressed: BoxLook,
}

impl Default for MenuLook {
    fn default() -> Self {
        let text = TextLook::new(24.0)
            .with_color([0.95, 0.95, 0.95, 1.0])
            .with_align(TextAlign::Center);
        Self {
            text,
            label_size: 32.0,
            button: [280.0, 52.0],
            widest_row: 0.8,
            gap: 12.0,
            padding: 24.0,
            panel: BoxLook::new([0.01, 0.01, 0.015, 0.85]).with_corner(12.0),
            normal: BoxLook::new([0.05, 0.05, 0.06, 1.0]).with_corner(8.0),
            focused: BoxLook::new([0.25, 0.32, 0.6, 1.0])
                .with_corner(8.0)
                .with_border(2.0, [0.9, 0.9, 1.0, 1.0]),
            pressed: BoxLook::new([0.12, 0.15, 0.35, 1.0])
                .with_corner(8.0)
                .with_border(2.0, [0.9, 0.9, 1.0, 1.0]),
        }
    }
}

/// What a box looks like: a panel, or a button in one of its states.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoxLook {
    /// The colour inside.
    pub color: [f32; 4],
    /// The width of the line along the inside of the edge. Zero for none.
    pub border: f32,
    /// The colour of that line.
    pub border_color: [f32; 4],
    /// The radius of the corners. Zero for square corners.
    pub corner: f32,
    /// The colour of the text on the box, in place of that of [`MenuLook::text`]. `None` for
    /// that colour.
    pub text_color: Option<[f32; 4]>,
}

impl Default for BoxLook {
    fn default() -> Self {
        Self::new([0.0; 4])
    }
}

impl BoxLook {
    /// A box of one colour, with square corners and no border.
    #[must_use]
    pub fn new(color: [f32; 4]) -> Self {
        Self {
            color,
            border: 0.0,
            border_color: [0.0; 4],
            corner: 0.0,
            text_color: None,
        }
    }

    /// The same with a border.
    #[must_use]
    pub fn with_border(mut self, width: f32, color: [f32; 4]) -> Self {
        self.border = width;
        self.border_color = color;
        self
    }

    /// The same with round corners.
    #[must_use]
    pub fn with_corner(mut self, radius: f32) -> Self {
        self.corner = radius;
        self
    }

    /// The same with another colour of the text on it.
    #[must_use]
    pub fn with_text_color(mut self, color: [f32; 4]) -> Self {
        self.text_color = Some(color);
        self
    }
}
