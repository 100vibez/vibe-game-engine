//! The texts of the start and the finish: how large they are and where they stand.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use vibe_engine::ecs::{Commands, OptionalRes, Query};
use vibe_engine::prelude::*;
use vibe_engine::render::{DisplayScale, ScreenSize};

use crate::screen;

/// The ivory and the copper of the letters, and the charcoal around them.
const COLOURS: (Vec4, Vec4, Vec4) = (
    Vec4::new(0.95, 0.92, 0.84, 1.0),
    Vec4::new(0.85, 0.47, 0.26, 1.0),
    Vec4::new(0.07, 0.07, 0.08, 0.84),
);

/// One of the texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The name, the countdown or the time, in the middle.
    Name,
    /// The keys, or what the time was worth, under it.
    Keys,
    /// The other keys, under them.
    More,
    /// The clock of the run, at the top.
    Clock,
    /// What to do now, at the lower left.
    Strip,
}
component!(Line);

/// The texts, with the size of the type, the width of the dark edge and the place of each in a
/// picture 1080 high. The keys lie over the dash: their wide edge makes a dark band.
const PLACES: [(Line, [f32; 2], ScreenPlace, [f32; 2]); 5] = [
    (Line::Name, [84.0, 3.0], ScreenPlace::Center, [0.0, -70.0]),
    (Line::Keys, [26.0, 9.0], ScreenPlace::Center, [0.0, 40.0]),
    (Line::More, [22.0, 9.0], ScreenPlace::Center, [0.0, 84.0]),
    (Line::Clock, [44.0, 3.0], ScreenPlace::Top, [0.0, 34.0]),
    (
        Line::Strip,
        [34.0, 3.0],
        ScreenPlace::BottomLeft,
        [47.0, -62.0],
    ),
];

/// Makes the texts, empty.
pub(super) fn make(mut commands: Commands) {
    for (line, _, place, offset) in PLACES {
        commands.spawn((line, TextOnScreen::new("").at(place, offset)));
    }
}

/// Gives the texts their sizes and places for the height of the picture.
pub(super) fn fit(
    screen: (OptionalRes<ScreenSize>, OptionalRes<DisplayScale>),
    mut texts: Query<(&Line, &mut TextOnScreen)>,
) {
    let unit = screen::unit(screen.0.get(), screen.1.get());
    for (line, mut text) in &mut texts {
        for (_, [size, edge], _, offset) in PLACES.iter().filter(|place| place.0 == *line) {
            let colour = if *line == Line::Name {
                COLOURS.1
            } else {
                COLOURS.0
            };
            let look = TextLook::new(size * unit)
                .with_color(colour)
                .with_outline(edge * unit, COLOURS.2);
            let offset = offset.map(|away| away * unit);
            if text.look != look || text.offset != offset {
                (text.look, text.offset) = (look, offset);
            }
        }
    }
}
