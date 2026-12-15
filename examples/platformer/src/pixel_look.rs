//! The look of the menus and the texts: the font of `make_font.py`, the colours of the
//! pictures, square corners, and every length a whole number of pixels of the pictures.
//!
//! The engine draws menus and texts over the picture at the size of the window, in its units.
//! The picture of the game is shown as large as whole pixels allow ([`crate::VIEW`]), so
//! [`fit_to_screen`] sets every length to as many pixels of the screen as a pixel of the
//! pictures is there. The letters of the font are 8 of its pixels high with the space below
//! them, and are drawn at 8, 16 or 24 times that, so their edges are on the pixels of the
//! screen.

use vibe_engine::prelude::*;
use vibe_engine::render::{DisplayScale, ScreenSize};
use vibe_engine::ui::BoxLook;

use crate::VIEW;

/// The font of the menus, against the asset root.
pub const FONT: &str = "fonts/pixels.ttf";

/// The height of the font, in pixels of its letters. A letter is 5 × 7 of them.
const FONT_PIXELS: f32 = 8.0;

/// The colours, those of the pictures (`draw_pictures.py`), as the pictures store them.
const OUTLINE: [u8; 3] = [26, 28, 44];
const CAP: [u8; 3] = [177, 62, 83];
const DARK_CAP: [u8; 3] = [120, 40, 60];
const SKIN: [u8; 3] = [255, 205, 117];
const STONE: [u8; 3] = [86, 108, 134];
const CLOUD: [u8; 3] = [244, 244, 244];

/// How a menu or a text looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The name of the game, large.
    Title,
    /// A line of help, small.
    Help,
    /// Buttons without a panel.
    Buttons,
    /// A panel with a heading and buttons, or a message.
    Panel,
}

/// A menu or a text of the game: its look, and how far it is from the middle of the screen,
/// in pixels of the pictures, to the right and down.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub look: Look,
    pub offset: [f32; 2],
}
component!(Placed);

/// The length of a pixel of the pictures, in the units of the window size, for which the
/// menus and the texts were last laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PixelSize(pub f32);
resource!(PixelSize);

/// How many pixels of the screen a pixel of the pictures is: as many as fit the view into
/// the screen, at least one.
#[must_use]
pub fn pixels_per_pixel(screen: [u32; 2]) -> u32 {
    (screen[0] / VIEW.0).min(screen[1] / VIEW.1).max(1)
}

/// Sets the sizes of the menus and the texts to the screen, when it changes. Before the
/// first picture the screen is taken to be 1920 × 1080.
pub(crate) fn fit_to_screen(
    (screen, scale): (OptionalRes<ScreenSize>, OptionalRes<DisplayScale>),
    mut size: ResMut<PixelSize>,
    mut menus: Query<(&Placed, &mut Menu)>,
    mut texts: Query<(&Placed, &mut TextOnScreen)>,
) {
    let screen = screen.get().map_or([1920, 1080], |s| [s.width, s.height]);
    let scale = scale.get().map_or(1.0, |scale| scale.0);
    let unit = pixels_per_pixel(screen) as f32 / scale;
    if size.0 == unit {
        return;
    }
    size.0 = unit;
    for (placed, mut menu) in &mut menus {
        menu.look = menu_look(placed.look, unit);
        menu.offset = placed.offset.map(|length| length * unit);
    }
    for (placed, mut text) in &mut texts {
        text.look = text_look(placed.look, unit);
        text.offset = placed.offset.map(|length| length * unit);
    }
}

/// The look of a text, with a pixel of the pictures `unit` long. Its shadow is one pixel of
/// the pictures to the right and down.
#[must_use]
pub fn text_look(look: Look, unit: f32) -> TextLook {
    let (letter, colour) = match look {
        Look::Title => (3.0, CLOUD),
        Look::Help => (1.0, CLOUD),
        Look::Buttons | Look::Panel => (1.0, CLOUD),
    };
    TextLook::new(FONT_PIXELS * letter * unit)
        .with_font(FONT)
        .with_color(linear(colour, 1.0))
        .with_align(TextAlign::Center)
        .with_shadow(unit, linear(OUTLINE, 1.0))
}

/// The look of a menu, with a pixel of the pictures `unit` long.
#[must_use]
pub fn menu_look(look: Look, unit: f32) -> MenuLook {
    let line = unit;
    let normal = BoxLook::new(linear(OUTLINE, 0.9)).with_border(line, linear(STONE, 1.0));
    let lit = BoxLook::new(linear(CAP, 1.0))
        .with_border(line, linear(SKIN, 1.0))
        .with_text_color(linear(SKIN, 1.0));
    let held = BoxLook::new(linear(DARK_CAP, 1.0))
        .with_border(line, linear(SKIN, 1.0))
        .with_text_color(linear(SKIN, 1.0));
    let panel = match look {
        Look::Panel => BoxLook::new(linear(OUTLINE, 0.92)).with_border(line, linear(STONE, 1.0)),
        Look::Title | Look::Help | Look::Buttons => BoxLook::default(),
    };
    MenuLook {
        text: text_look(Look::Buttons, unit),
        label_size: FONT_PIXELS * 2.0 * unit,
        button: [104.0 * unit, 16.0 * unit],
        gap: 4.0 * unit,
        padding: 8.0 * unit,
        panel,
        normal,
        focused: lit,
        pressed: held,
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
    fn a_pixel_of_the_pictures_is_as_large_as_the_view_in_the_screen() {
        assert_eq!(pixels_per_pixel([1920, 1080]), 4);
        assert_eq!(pixels_per_pixel([3840, 2160]), 8);
        assert_eq!(pixels_per_pixel([1280, 720]), 2);
        assert_eq!(pixels_per_pixel([2000, 1080]), 4);
        assert_eq!(pixels_per_pixel([300, 200]), 1);
    }

    #[test]
    fn the_letters_are_whole_pixels_of_the_screen() {
        let look = menu_look(Look::Panel, 4.0);
        assert_eq!(look.text.size, 32.0);
        assert_eq!(look.label_size, 64.0);
        assert_eq!(text_look(Look::Title, 4.0).size, 96.0);
        assert_eq!(look.button, [416.0, 64.0]);
    }

    #[test]
    fn colours_are_linear() {
        assert_eq!(linear([0, 0, 0], 1.0), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(linear([255, 255, 255], 0.5), [1.0, 1.0, 1.0, 0.5]);
        assert!((linear([128, 0, 0], 1.0)[0] - 0.2158).abs() < 1e-3);
    }
}
