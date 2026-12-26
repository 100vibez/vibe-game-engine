//! The look of the menus: the font of `make_font.py`, the colours of the pictures, square
//! corners, and every length a whole number of pixels of the pictures.
//!
//! The menus are laid out in the pixels of the view ([`crate::VIEW`], `MenuUnits::ViewPixels`),
//! which are those of the pictures. The engine draws them on whole pixels of the view and shows
//! them with it, as large as whole pixels allow, in any window. The letters of the font are 8
//! of its pixels high with the space below them, and are drawn at 8, 16 or 24 pixels of the
//! view. Every panel is opaque, so nothing of the level shows through it.

use vibe_engine::prelude::*;
use vibe_engine::ui::BoxLook;

use crate::VIEW;

/// The font of the menus, against the asset root.
pub const FONT: &str = "fonts/pixels.ttf";

/// The height of the font, in pixels of its letters. A letter is 5 × 7 of them.
const FONT_PIXELS: f32 = 8.0;

/// How much of the picture behind the pause menu the dark layer covers.
pub const DIM: f32 = 0.5;

/// The colours, those of the pictures (`draw_pictures.py`), as the pictures store them.
pub const OUTLINE: [u8; 3] = [26, 28, 44];
pub const PANEL: [u8; 3] = [51, 60, 87];
pub const CAP: [u8; 3] = [177, 62, 83];
pub const DARK_CAP: [u8; 3] = [120, 40, 60];
pub const SKIN: [u8; 3] = [255, 205, 117];
pub const STONE: [u8; 3] = [86, 108, 134];
pub const CLOUD: [u8; 3] = [244, 244, 244];

/// How a menu looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The name of the game, large, over Start and Quit.
    Title,
    /// A line of help, small.
    Help,
    /// A heading and buttons, or a message.
    Panel,
    /// A dark layer over the whole picture, behind the pause menu.
    Dim,
}

/// A menu with a look, in the pixels of the view, `down` of them below the middle of the view.
#[must_use]
pub fn in_view(menu: Menu, look: Look, down: f32) -> Menu {
    menu.with_look(menu_look(look))
        .at(ScreenPlace::Center, [0.0, down])
        .with_units(MenuUnits::ViewPixels)
}

/// The look of the letters, one pixel of the pictures to a pixel of the font. Its shadow is
/// one pixel of the pictures to the right and down.
#[must_use]
pub fn text_look() -> TextLook {
    TextLook::new(FONT_PIXELS)
        .with_font(FONT)
        .with_color(linear(CLOUD, 1.0))
        .with_align(TextAlign::Center)
        .with_shadow(1.0, linear(OUTLINE, 1.0))
}

/// The look of a menu, in pixels of the pictures.
#[must_use]
pub fn menu_look(look: Look) -> MenuLook {
    let line = 1.0;
    let lit = BoxLook::new(linear(CAP, 1.0))
        .with_border(line, linear(SKIN, 1.0))
        .with_text_color(linear(SKIN, 1.0));
    // Pixels of the pictures: the size of a label's letters, the width of the column and the
    // space around it.
    let (letter, width, padding) = match look {
        Look::Title => (3.0, 184.0, 10.0),
        Look::Help => (1.0, 288.0, 4.0),
        Look::Panel => (2.0, 104.0, 8.0),
        Look::Dim => (1.0, 0.0, VIEW.0 as f32),
    };
    let panel = match look {
        Look::Dim => BoxLook::new(linear(OUTLINE, DIM)),
        Look::Title | Look::Help | Look::Panel => {
            BoxLook::new(linear(PANEL, 1.0)).with_border(line, linear(STONE, 1.0))
        }
    };
    MenuLook {
        text: text_look(),
        label_size: FONT_PIXELS * letter,
        button: [width, 16.0],
        gap: 4.0,
        padding,
        panel,
        normal: BoxLook::new(linear(OUTLINE, 1.0)).with_border(line, linear(STONE, 1.0)),
        focused: lit,
        pressed: BoxLook::new(linear(DARK_CAP, 1.0))
            .with_border(line, linear(SKIN, 1.0))
            .with_text_color(linear(SKIN, 1.0)),
        ..MenuLook::default()
    }
}

/// A colour as the pictures store it, as the engine takes it: linear, with an alpha.
#[must_use]
pub fn linear(colour: [u8; 3], alpha: f32) -> [f32; 4] {
    let channel = |value: u8| {
        let value = f32::from(value) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    [
        channel(colour[0]),
        channel(colour[1]),
        channel(colour[2]),
        alpha,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_letters_are_whole_pixels_of_the_view() {
        let look = menu_look(Look::Panel);
        assert_eq!(look.text.size, 8.0);
        assert_eq!(look.label_size, 16.0);
        assert_eq!(menu_look(Look::Title).label_size, 24.0);
        assert_eq!(look.button, [104.0, 16.0]);
    }

    #[test]
    fn the_dark_layer_covers_the_view() {
        let look = menu_look(Look::Dim);
        assert!(2.0 * look.padding >= VIEW.0 as f32);
        assert!(2.0 * look.padding >= VIEW.1 as f32);
        assert_eq!(look.panel.color[3], DIM);
    }

    #[test]
    fn colours_are_linear() {
        assert_eq!(linear([0, 0, 0], 1.0), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(linear([255, 255, 255], 0.5), [1.0, 1.0, 1.0, 0.5]);
        assert!((linear([128, 0, 0], 1.0)[0] - 0.2158).abs() < 1e-3);
    }
}
