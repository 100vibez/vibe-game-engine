//! What is written over the picture: the speed and the gear at the lower right, in both
//! views. And, when asked for, a line of numbers for somebody who measures.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use vibe_engine::ecs::{Commands, OptionalRes, Query, Res};
use vibe_engine::prelude::*;
use vibe_engine::render::{DisplayScale, ScreenSize};

use crate::chase::Chase;
use crate::game::{Driven, Keys};

/// The ivory of the speed and the copper of the gear.
const COLOURS: (Vec4, Vec4) = (
    Vec4::new(0.95, 0.92, 0.84, 1.0),
    Vec4::new(0.85, 0.47, 0.26, 1.0),
);
/// The charcoal behind the letters.
const CHARCOAL: Vec4 = Vec4::new(0.07, 0.07, 0.08, 0.84);
/// The speed, its unit and the gear on the sheet of the drive screen, for a picture 1080
/// high: the size of the type, how far from the right edge of the picture the digits end
/// (the speed) or have their middle (the unit and the gear), and how far their baseline
/// is over the bottom edge. The block of the sheet is 314 wide and 104 high and ends 56
/// from the right and from the bottom.
const SHEET: [(f32, f32, f32); 3] = [(75.0, 228.0, 82.0), (24.0, 183.0, 88.0), (56.0, 96.0, 87.0)];
/// The font of the engine, in parts of the size of its type: how far the box of a text
/// reaches under its baseline and to the right of its ink, and the half width of the
/// unit and of one digit of the gear.
const FONT: (f32, f32, [f32; 3]) = (0.30, 0.08, [0.0, 1.08, 0.215]);
/// The width of the charcoal around the letters, on the sheet.
const AROUND: f32 = 3.6;

/// What is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    /// The speed and the gear are written.
    pub speed: bool,
    /// The line of numbers is written.
    pub numbers: bool,
    /// The car is parked, or the title is shown: the speed and the gear are not written.
    pub parked: bool,
}
resource!(Block);

/// One of the texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Written {
    /// The speed in km/h, a whole number.
    Speed,
    /// Its unit.
    Unit,
    /// The gear.
    Gear,
    /// The line of numbers.
    Numbers,
    /// The name of the view, after it was chosen.
    View,
}
component!(Written);

/// Adds the texts and their system.
pub fn set_up(app: &mut App) {
    app.insert_resource(Block {
        speed: true,
        numbers: std::env::var_os("COPPER_NUMBERS").is_some(),
        parked: false,
    });
    app.add_startup_system(make);
    app.add_system(write);
}

/// One pixel of a picture 1080 high, in the units that a text is placed in, so that all texts
/// take the same part of every window.
#[must_use]
pub fn unit(size: Option<&ScreenSize>, scale: Option<&DisplayScale>) -> f32 {
    let high = size.map_or(900.0, |size| size.height as f32);
    high / 1080.0 / scale.map_or(1.0, |scale| scale.0)
}

/// The size of a text of the block and where the corner of its box is from the lower
/// right corner of the picture, for one pixel of the sheet in the units of the window.
fn placed(text: usize, unit: f32) -> (f32, [f32; 2]) {
    let (size, from_right, baseline) = SHEET[text];
    let ink_ends = from_right - FONT.2[text] * size;
    let right = -(ink_ends - FONT.1 * size) * unit;
    let down = -(baseline - FONT.0 * size) * unit;
    (size * unit, [right, down])
}

/// Makes the texts. The block gets its sizes and places in every frame, by the height of
/// the picture.
pub(crate) fn make(mut commands: Commands) {
    let text = || TextOnScreen::new("").at(ScreenPlace::BottomRight, [0.0, 0.0]);
    commands.spawn((Written::Speed, text()));
    commands.spawn((Written::Unit, text()));
    commands.spawn((Written::Gear, text()));
    let numbers = TextOnScreen::new("")
        .with_look(TextLook::new(22.0))
        .at(ScreenPlace::TopLeft, [16.0, 16.0]);
    commands.spawn((Written::Numbers, numbers));
    let look = TextLook::new(30.0)
        .with_color(COLOURS.0)
        .with_outline(3.0, CHARCOAL);
    let name = TextOnScreen::new("").with_look(look);
    commands.spawn((Written::View, name.at(ScreenPlace::Bottom, [0.0, -64.0])));
}

/// Writes the texts. The speed is that along the nose of the car, without what its
/// springs do. At a fixed eye of the design the block is not written.
fn write(
    block: Res<Block>,
    chase: Res<Chase>,
    keys: Res<Keys>,
    driven: Res<Driven>,
    screen: (OptionalRes<ScreenSize>, OptionalRes<DisplayScale>),
    mut texts: Query<(&Written, &mut TextOnScreen)>,
) {
    let shows = block.speed && !block.parked && chase.fixed.is_none();
    let unit = unit(screen.0.get(), screen.1.get());
    for (written, mut shown) in &mut texts {
        let of_block = match written {
            Written::Speed => Some((0, COLOURS.0)),
            Written::Unit => Some((1, COLOURS.0)),
            Written::Gear => Some((2, COLOURS.1)),
            Written::Numbers | Written::View => None,
        };
        if let Some((text, colour)) = of_block {
            let (size, offset) = placed(text, unit);
            let look = TextLook::new(size)
                .with_color(colour)
                .with_outline(AROUND * unit, CHARCOAL);
            if shown.look != look || shown.offset != offset {
                shown.look = look;
                shown.offset = offset;
            }
        }
        let text = match written {
            Written::Speed if shows => format!("{:.0}", (driven.speed.abs() * 3.6).round()),
            Written::Unit if shows => "km/h".to_owned(),
            Written::Gear if shows => driven.gear.shown(),
            Written::Numbers if block.numbers => format!(
                "{:.1} m   {:+.2} m right   {:.0} rpm{}",
                driven.station,
                driven.right,
                driven.rpm,
                if keys.autopilot { "   autopilot" } else { "" },
            ),
            Written::View if chase.named > 0.0 && chase.fixed.is_none() => {
                chase.view().name().to_owned()
            }
            _ => String::new(),
        };
        if shown.text != text {
            shown.text = text;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_is_at_the_place_of_the_sheet_at_every_height_of_the_picture() {
        // At 1080 high: the speed is 75 high, its ink ends 228 from the right, and its
        // baseline is 82 over the bottom, so its box ends 6 nearer to the right edge and
        // 22.5 under the baseline.
        let (size, [right, down]) = placed(0, 1.0);
        assert_eq!(size, 75.0);
        assert!((right + 222.0).abs() < 0.01 && (down + 59.5).abs() < 0.01);
        // The gear has its middle 96 from the right: its ink ends 12 nearer.
        let (size, [right, _]) = placed(2, 1.0);
        assert_eq!(size, 56.0);
        assert!((right + 79.48).abs() < 0.01, "{right}");
        // At 680 high on a display that draws a text 1.25 times as large, all is smaller.
        let unit = 680.0 / 1080.0 / 1.25;
        let (size, [right, down]) = placed(0, unit);
        assert!((size * 1.25 - 47.2).abs() < 0.1);
        assert!((right * 1.25 + 139.8).abs() < 0.1 && (down * 1.25 + 37.5).abs() < 0.1);
    }
}
