//! What is written over the picture: the speed and the gear at the lower right, in both
//! views. And, when asked for, a line of numbers for somebody who measures.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use vibe_engine::ecs::{Commands, Query, Res};
use vibe_engine::prelude::*;

use crate::chase::Chase;
use crate::game::{Driven, Keys};

/// The ivory of the speed and the copper of the gear.
const COLOURS: (Vec4, Vec4) = (
    Vec4::new(0.95, 0.92, 0.84, 1.0),
    Vec4::new(0.85, 0.47, 0.26, 1.0),
);
/// The charcoal behind the letters.
const CHARCOAL: Vec4 = Vec4::new(0.07, 0.07, 0.08, 0.84);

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

/// Makes the texts. Their places are those of the sheet of the drive screen, for a
/// picture 900 high: the block ends 47 from the right and from the bottom.
fn make(mut commands: Commands) {
    let text = |size: f32, colour: Vec4, right: f32, down: f32| {
        let look = TextLook::new(size)
            .with_color(colour)
            .with_outline(3.0, CHARCOAL);
        TextOnScreen::new("")
            .with_look(look)
            .at(ScreenPlace::BottomRight, [right, down])
    };
    commands.spawn((Written::Speed, text(62.0, COLOURS.0, -190.0, -58.0)));
    commands.spawn((Written::Unit, text(20.0, COLOURS.0, -120.0, -66.0)));
    commands.spawn((Written::Gear, text(47.0, COLOURS.1, -62.0, -62.0)));
    let numbers = TextOnScreen::new("")
        .with_look(TextLook::new(22.0))
        .at(ScreenPlace::TopLeft, [16.0, 16.0]);
    commands.spawn((Written::Numbers, numbers));
}

/// Writes the texts. The speed is that along the nose of the car, without what its
/// springs do. At a fixed eye of the design the block is not written.
fn write(
    block: Res<Block>,
    chase: Res<Chase>,
    keys: Res<Keys>,
    driven: Res<Driven>,
    mut texts: Query<(&Written, &mut TextOnScreen)>,
) {
    let shows = block.speed && !block.parked && chase.fixed.is_none();
    for (written, mut shown) in &mut texts {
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
            _ => String::new(),
        };
        if shown.text != text {
            shown.text = text;
        }
    }
}
