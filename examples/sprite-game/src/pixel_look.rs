//! The look of the menus: the font of `make_font.py`, the colours of the pictures, square
//! corners, and every length a whole number of pixels of the pictures.
//!
//! The menus are laid out in the pixels of the view ([`crate::VIEW`], `MenuUnits::ViewPixels`),
//! which are those of the pictures. The engine draws them on whole pixels of the view and shows
//! them with it, as large as whole pixels allow: 6 times in a window of 1920 × 1080, 12 times
//! in one of 3840 × 2160. The letters of the font are 8 of its pixels high with the space below
//! them, and are drawn at 8 or 16 pixels of the view. Every panel is opaque, so nothing of the
//! meadow shows through it.
//!
//! The score at the upper left corner of the view is a text on the screen, which the engine
//! draws at the size of the window: `fit_score_to_screen` sets its size and its place to as
//! many pixels of the screen as a pixel of the pictures is there. It is written in the same
//! font, at the same size as the buttons, with the same shadow.

use vibe_engine::prelude::*;
use vibe_engine::render::{DisplayScale, ScreenSize};
use vibe_engine::ui::BoxLook;

use crate::VIEW;

/// The font of the menus, against the asset root.
pub const FONT: &str = "fonts/pixels.ttf";

/// The height of the font, in pixels of its letters. A letter is 5 × 7 of them.
const FONT_PIXELS: f32 = 8.0;

/// How much of the picture behind the pause menu the dark layer covers.
pub const DIM: f32 = 0.5;

/// The colours, those of the pictures `hero.png` and `meadow.png`, as the pictures store them.
pub const PLUM: [u8; 3] = [58, 31, 51];
pub const FOREST: [u8; 3] = [44, 74, 58];
pub const LEAF: [u8; 3] = [87, 160, 92];
pub const CREAM: [u8; 3] = [255, 243, 220];
pub const STAR: [u8; 3] = [255, 210, 63];
pub const PALE_STAR: [u8; 3] = [255, 243, 160];
pub const AMBER: [u8; 3] = [240, 154, 44];
pub const RED: [u8; 3] = [163, 35, 64];

/// How a menu looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The name of the game, large, over Start and Quit.
    Title,
    /// A line of help, small.
    Help,
    /// A heading and buttons.
    Panel,
    /// A message of two lines, large.
    Message,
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

/// The size of the screen and the scale of the display for which the score was last placed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScoreFitted(pub Option<([u32; 2], f32)>);
resource!(ScoreFitted);

/// How many pixels of the screen a pixel of the pictures is: as many as fit the view into
/// the screen, at least one.
#[must_use]
pub fn pixels_per_pixel(screen: [u32; 2]) -> u32 {
    (screen[0] / VIEW.0).min(screen[1] / VIEW.1).max(1)
}

/// Sets the size and the place of the score to the screen, when it changes. Before the first
/// picture the screen is taken to be 1920 × 1080.
pub(crate) fn fit_score_to_screen(
    (screen, scale): (OptionalRes<ScreenSize>, OptionalRes<DisplayScale>),
    mut fitted: ResMut<ScoreFitted>,
    mut texts: Query<(&Name, &mut TextOnScreen)>,
) {
    let screen = screen.get().map_or([1920, 1080], |s| [s.width, s.height]);
    let scale = scale.get().map_or(1.0, |scale| scale.0);
    if fitted.0 == Some((screen, scale)) {
        return;
    }
    fitted.0 = Some((screen, scale));
    let unit = pixels_per_pixel(screen) as f32 / scale;
    let score = texts.iter_mut().find(|(name, _)| name.as_str() == "Score");
    if let Some((_, mut text)) = score {
        text.look = text_look(1.0, unit).with_align(TextAlign::Left);
        text.place = ScreenPlace::TopLeft;
        text.offset = score_offset(screen, scale);
    }
}

/// Where the score is, in the units of the window: its letters 4 pixels of the pictures from
/// the upper left corner of the view, which is in the middle of the screen, on the pixels of
/// the pictures.
///
/// A line of text is 1.3 times the size of its font high, and the letters are in its middle:
/// 0.15 of the size below its top, rounded to a pixel of the screen. The offset takes that
/// away, so the letters begin on a pixel of the pictures.
#[must_use]
pub fn score_offset(screen: [u32; 2], scale: f32) -> [f32; 2] {
    let pixel = pixels_per_pixel(screen);
    let view = [VIEW.0, VIEW.1];
    let corner = |axis: usize| (screen[axis].saturating_sub(view[axis] * pixel) / 2) as f32;
    let above = (0.15 * FONT_PIXELS * pixel as f32).round();
    let inside = (4 * pixel) as f32;
    [corner(0) + inside, corner(1) + inside - above].map(|length| length / scale)
}

/// The look of the letters, `letter` pixels of the pictures to a pixel of the font, with a
/// pixel of the pictures `unit` long. Its shadow is one pixel of the pictures to the right
/// and down.
#[must_use]
pub fn text_look(letter: f32, unit: f32) -> TextLook {
    TextLook::new(FONT_PIXELS * letter * unit)
        .with_font(FONT)
        .with_color(linear(CREAM, 1.0))
        .with_align(TextAlign::Center)
        .with_shadow(unit, linear(PLUM, 1.0))
}

/// The look of a menu, in pixels of the pictures.
#[must_use]
pub fn menu_look(look: Look) -> MenuLook {
    let line = 1.0;
    // Pixels of the pictures: the size of a label's letters, the width of the column and the
    // space around it.
    let (letter, width, padding) = match look {
        Look::Title => (2.0, 152.0, 8.0),
        Look::Help => (1.0, 208.0, 3.0),
        Look::Panel => (2.0, 96.0, 6.0),
        Look::Message => (2.0, 200.0, 8.0),
        Look::Dim => (1.0, 0.0, VIEW.0 as f32),
    };
    let panel = match look {
        Look::Dim => BoxLook::new(linear(PLUM, DIM)),
        Look::Title | Look::Help | Look::Panel | Look::Message => {
            BoxLook::new(linear(FOREST, 1.0)).with_border(line, linear(LEAF, 1.0))
        }
    };
    let lit = |fill| {
        BoxLook::new(linear(fill, 1.0))
            .with_border(line, linear(PALE_STAR, 1.0))
            .with_text_color(linear(RED, 1.0))
    };
    MenuLook {
        text: text_look(1.0, 1.0),
        label_size: FONT_PIXELS * letter,
        button: [width, 14.0],
        gap: 4.0,
        padding,
        panel,
        normal: BoxLook::new(linear(PLUM, 1.0)).with_border(line, linear(LEAF, 1.0)),
        focused: lit(STAR),
        pressed: lit(AMBER),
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
    fn a_pixel_of_the_pictures_is_as_large_as_the_view_in_the_screen() {
        assert_eq!(pixels_per_pixel([1920, 1080]), 6);
        assert_eq!(pixels_per_pixel([3840, 2160]), 12);
        assert_eq!(pixels_per_pixel([1280, 720]), 4);
        assert_eq!(pixels_per_pixel([2000, 1080]), 6);
        assert_eq!(pixels_per_pixel([300, 200]), 1);
    }

    #[test]
    fn the_letters_are_whole_pixels_of_the_view() {
        let look = menu_look(Look::Panel);
        assert_eq!(look.text.size, 8.0);
        assert_eq!(look.label_size, 16.0);
        assert_eq!(menu_look(Look::Title).label_size, 16.0);
        assert_eq!(look.button, [96.0, 14.0]);
        assert_eq!(text_look(1.0, 6.0).size, 48.0);
    }

    #[test]
    fn the_score_is_four_pixels_inside_the_corner_of_the_view() {
        // The letters of 48 pixels are 7 below the top of their line, of 96 pixels 14.
        assert_eq!(score_offset([1920, 1080], 1.0), [24.0, 17.0]);
        assert_eq!(score_offset([3840, 2160], 2.0), [24.0, 17.0]);
        // A wider window: the view of 1920 × 1080 is in its middle.
        assert_eq!(score_offset([2000, 1080], 1.0), [64.0, 17.0]);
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
