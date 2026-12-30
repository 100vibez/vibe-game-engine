//! The start and the stop of the first drive: the title, the stop after 420 m, and the
//! second pass in the other view.
//!
//! The sheet of the drive flow has a still and three strips as pictures, with fades. The
//! engine writes text on the screen and no pictures, so their words are written as text
//! and nothing fades.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use vibe_engine::ecs::{Commands, OptionalRes, Query, Res, ResMut};
use vibe_engine::prelude::*;

use crate::chase::Chase;
use crate::driving::Controls;
use crate::game::{Driven, Keys};
use crate::road::FIRST_DRIVE;
use crate::screen::Block;
use crate::views::View;

/// Under this speed the car has stopped, in m/s, when it is under it for this many seconds.
const STOPPED: (f32, f32) = (0.3, 0.8);
/// How far after the end of the drive a driver who does not stop is taken off the road, in
/// metres.
const TOO_FAR: f64 = 65.0;
/// How far before the barrier at the end of a route the driver is told to brake, in metres. Who
/// stops from there on has arrived: at the barrier itself the middle of the car is still some
/// metres before the end.
const ARRIVES: f64 = 90.0;
/// The keys of the title, and under them those that a driver finds no other way.
const KEYS: (&str, &str) = (
    "W  throttle      S  brake      A D  steering      C V  views      Enter  start",
    "R  back on the road      Backspace  to the start      1 to 6  each view      \
     Q E or mouse held  look around      Esc  frees the mouse",
);
/// The ivory and the copper of the letters, and the charcoal around them.
const COLOURS: (Vec4, Vec4, Vec4) = (
    Vec4::new(0.95, 0.92, 0.84, 1.0),
    Vec4::new(0.85, 0.47, 0.26, 1.0),
    Vec4::new(0.07, 0.07, 0.08, 0.84),
);

/// Where the drive is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Stage {
    /// The title: the car stands, and Enter starts.
    #[default]
    Title,
    /// The drive.
    Driving,
    /// The car has stopped after 420 m: Enter drives again in the other view.
    Parked,
    /// The driver did not stop: the car is held, and Enter drives again in the other view.
    TooFar,
}

/// The start and the stop.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Flow {
    /// Where the drive is.
    pub stage: Stage,
    /// The pedals and the steering do nothing until all of them have been released.
    pub waits_for_neutral: bool,
    /// The seconds that the car has been slow after 420 m.
    slow: f32,
    /// The station at which the drive ends, where it is not the 420 m of the first drive:
    /// the end of the route of a pack.
    pub end: Option<f64>,
}
resource!(Flow);

impl Flow {
    /// The station from which a car that stops has arrived, and the one from which a driver
    /// who does not stop is taken off the road.
    fn ends(&self) -> (f64, f64) {
        match self.end {
            Some(end) => (end - ARRIVES, end + TOO_FAR),
            None => (FIRST_DRIVE, FIRST_DRIVE + TOO_FAR),
        }
    }
}

/// One of the texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The name, in the middle.
    Name,
    /// The keys, under it.
    Keys,
    /// The other keys, under them.
    More,
    /// What to do now, at the lower left.
    Strip,
}
component!(Line);

/// Adds the start and the stop to a game that a person drives.
pub fn set_up(app: &mut App) {
    app.insert_resource(Flow::default());
    app.add_startup_system(make);
    app.add_system(run);
}

fn make(mut commands: Commands) {
    let text = |size: f32, colour: Vec4, place: ScreenPlace, offset: [f32; 2]| {
        let look = TextLook::new(size)
            .with_color(colour)
            .with_outline(3.0, COLOURS.2);
        TextOnScreen::new("").with_look(look).at(place, offset)
    };
    let middle = ScreenPlace::Center;
    commands.spawn((Line::Name, text(84.0, COLOURS.1, middle, [0.0, -70.0])));
    commands.spawn((Line::Keys, text(26.0, COLOURS.0, middle, [0.0, 40.0])));
    commands.spawn((Line::More, text(22.0, COLOURS.0, middle, [0.0, 84.0])));
    let corner = ScreenPlace::BottomLeft;
    commands.spawn((Line::Strip, text(34.0, COLOURS.0, corner, [47.0, -62.0])));
}

/// What the stage writes: the name, the keys, and the strip.
fn words(flow: &Flow, chase: &Chase, driven: &Driven) -> (&'static str, &'static str, String) {
    let other = if chase.from_the_seat() {
        "from behind the car"
    } else {
        "from the driver's seat"
    };
    let keys = KEYS.0;
    match flow.stage {
        Stage::Title => ("The Copper Cut", keys, String::new()),
        Stage::TooFar => (
            "The Copper Cut",
            "The road ends here.      Enter  drive again",
            String::new(),
        ),
        Stage::Driving if driven.station >= flow.ends().0 && driven.speed > STOPPED.0 => {
            ("", "", "Brake".to_owned())
        }
        Stage::Driving => ("", "", String::new()),
        Stage::Parked => (
            "",
            "",
            format!("Enter  drive again {other}      R  again in this view"),
        ),
    }
}

/// Moves the drive from one stage to the next. `asked` says whether Enter was pressed and
/// whether the car is past 420 m; `seen` is its station, its speed and the seconds of
/// the frame.
fn advance(
    flow: &mut Flow,
    keys: &mut Keys,
    chase: &mut Chase,
    (enter, after): (bool, bool),
    (station, speed, seconds): (f64, f32, f32),
) {
    match flow.stage {
        Stage::Title if enter => flow.stage = Stage::Driving,
        Stage::Driving if station >= flow.ends().1 => flow.stage = Stage::TooFar,
        Stage::Driving if after && speed.abs() < STOPPED.0 => {
            flow.slow += seconds;
            if flow.slow >= STOPPED.1 {
                flow.stage = Stage::Parked;
            }
        }
        Stage::Driving => flow.slow = 0.0,
        Stage::Parked | Stage::TooFar if enter || keys.back_on_road => {
            // Enter drives again in the other view, R in the same.
            if enter {
                let is_seat = chase.from_the_seat();
                chase.choose(if is_seat { View::Near } else { View::Seat });
            }
            keys.back_on_road = false;
            keys.back_to_start = true;
            *flow = Flow {
                stage: Stage::Driving,
                waits_for_neutral: true,
                slow: 0.0,
                end: flow.end,
            };
        }
        Stage::Parked if !after => flow.stage = Stage::Driving,
        _ => {}
    }
}

/// One frame of the start and the stop. It runs after the keys are read, and changes what
/// they ask for.
pub fn run(
    time: Res<Time>,
    keyboard: Res<Keyboard>,
    seen: (Res<Driven>, OptionalRes<AssetQueue>),
    mut flow: ResMut<Flow>,
    mut keys: ResMut<Keys>,
    mut shown: (ResMut<Chase>, ResMut<Block>),
    mut texts: Query<(&Line, &mut TextOnScreen)>,
) {
    let (chase, block) = (&mut shown.0, &mut shown.1);
    let driven = &seen.0;
    // The drive starts when the road and the car are read and the car stands on it.
    let is_ready = seen.1.get().is_none_or(AssetQueue::is_idle) && driven.loads[0] > 0.0;
    let enter = keyboard.just_pressed(KeyCode::Enter) && is_ready;
    let after = driven.station >= flow.ends().0;
    advance(
        &mut flow,
        &mut keys,
        chase,
        (enter, after),
        (driven.station, driven.speed, time.delta_secs()),
    );
    if keys.back_to_start {
        flow.slow = 0.0;
        if flow.stage != Stage::Title {
            flow.stage = Stage::Driving;
        }
    }
    let is_neutral = keys.controls == Controls::default();
    flow.waits_for_neutral &= !is_neutral;
    let holds = matches!(flow.stage, Stage::Title | Stage::TooFar);
    if holds || flow.waits_for_neutral {
        keys.controls = Controls::default();
        keys.autopilot = false;
    }
    block.parked = flow.stage != Stage::Driving;
    let (name, line, strip) = words(&flow, chase, driven);
    let hidden = chase.fixed.is_some();
    for (written, mut text) in &mut texts {
        let wanted = match written {
            _ if hidden => "",
            Line::Name => name,
            Line::Keys => line,
            Line::More if line == KEYS.0 => KEYS.1,
            Line::More => "",
            Line::Strip => &strip,
        };
        if text.text != wanted {
            wanted.clone_into(&mut text.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stage after a second at rest at a station.
    fn after_a_rest(end: Option<f64>, station: f64) -> Stage {
        let mut flow = Flow {
            stage: Stage::Driving,
            end,
            ..Flow::default()
        };
        let (mut keys, mut chase) = (Keys::default(), Chase::default());
        for _ in 0..60 {
            let after = station >= flow.ends().0;
            let seen = (station, 0.0, 1.0 / 60.0);
            advance(&mut flow, &mut keys, &mut chase, (false, after), seen);
        }
        flow.stage
    }

    #[test]
    fn a_car_that_the_barrier_of_a_route_stops_has_arrived() {
        // The middle of the car is 2.7 m before the barrier then.
        assert_eq!(after_a_rest(Some(1288.0), 1285.3), Stage::Parked);
        assert_eq!(after_a_rest(Some(1288.0), 600.0), Stage::Driving);
        // On the first road only who has passed its end.
        assert_eq!(after_a_rest(None, 419.0), Stage::Driving);
        assert_eq!(after_a_rest(None, 421.0), Stage::Parked);
    }
}
