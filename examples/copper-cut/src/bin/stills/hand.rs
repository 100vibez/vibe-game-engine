//! A hand at the keys, that writes them to a file: `... --bin stills -- <folder> hand`.
//!
//! It drives the game without a window as a person with a keyboard would: it sees where the car
//! was [`LATE`] frames ago, decides fifteen times a second, and has keys that are down or up.
//! On the way it does what a person does who tries the car: it holds the car into a wall and
//! asks to be put back, and it brakes hard in the tightest bend. `<folder>/keys.json` has its
//! keys, for `... -- <folder> keys view-6`.

use std::collections::VecDeque;
use std::path::Path;

use copper_cut::autopilot::Autopilot;
use copper_cut::driving::{reach, Controls};
use copper_cut::flow::Stage;
use copper_cut::keyed::Keyed;
use copper_cut::route::Route;
use vibe_engine::input::InputRecorder;
use vibe_engine::prelude::*;

/// How many frames late the hand sees the car: a sixth of a second.
const LATE: usize = 10;
/// The hand decides once in so many frames.
const DECIDES: u32 = 4;
/// The drive is given up after so many frames: four minutes.
const MOST: u32 = 14_400;
/// The station at which the hand holds the car into the wall on the right, and that from which
/// it brakes in the bend to the left with a radius of 61 m.
const WALL: f64 = 316.0;
const BEND: f64 = 528.0;
/// How long it holds the car into the wall, waits, brakes in the bend, and looks at its time
/// after it has stopped, in frames.
const HOLDS: (u32, u32, u32, u32) = (130, 40, 75, 150);

/// The keys of a drive, in the order of [`Hand::down`].
const KEYS: [KeyCode; 6] = [
    KeyCode::W,
    KeyCode::S,
    KeyCode::A,
    KeyCode::D,
    KeyCode::Enter,
    KeyCode::R,
];

/// What the hand is about, and since which frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    Starts,
    Drives,
    HitsTheWall,
    WaitsAtTheWall,
    BrakesInTheBend,
    Stops,
    LooksAtItsTime,
    StartsAgain,
}

/// The hand.
struct Hand<'a> {
    route: &'a Route,
    /// What it saw: what the driver of the program would do there.
    seen: VecDeque<Controls>,
    /// Which keys are down.
    down: [bool; KEYS.len()],
    does: (Does, u32),
    /// What it has tried already: the wall and the brake.
    tried: (bool, bool),
}

impl Hand<'_> {
    /// Looks at the car, and says what the driver of the program would do.
    fn look(&mut self, game: &Keyed) -> Controls {
        let (body, driven) = (game.body().0, game.driven());
        let station = self.route.course.at(driven.station);
        let (course, lane) = (&self.route.course, self.route.lane);
        let driver = Autopilot::to_the_end(course, lane, self.route.end, station);
        let nose = (body.position.as_dvec3(), body.forward().as_dvec3());
        self.seen
            .push_back(driver.controls(station, nose, driven.speed));
        if self.seen.len() > LATE {
            self.seen.pop_front();
        }
        self.seen.front().copied().unwrap_or_default()
    }

    /// Goes on to the next thing when it is time.
    fn goes_on(&mut self, game: &Keyed, frame: u32) {
        let (driven, flow) = (game.driven(), game.flow());
        let (does, since) = self.does;
        let lasted = frame - since;
        let next = match does {
            Does::Starts if flow.stage == Stage::Driving => Does::Drives,
            Does::Drives if flow.stage == Stage::Finished => Does::Stops,
            Does::Drives if !self.tried.0 && driven.station > WALL => {
                self.tried.0 = true;
                Does::HitsTheWall
            }
            Does::Drives if !self.tried.1 && driven.station > BEND => {
                self.tried.1 = true;
                Does::BrakesInTheBend
            }
            Does::HitsTheWall if lasted > HOLDS.0 => Does::WaitsAtTheWall,
            Does::WaitsAtTheWall if lasted > HOLDS.1 => Does::Drives,
            Does::BrakesInTheBend if lasted > HOLDS.2 => Does::Drives,
            Does::Stops if driven.speed.abs() < 0.3 => Does::LooksAtItsTime,
            Does::LooksAtItsTime if lasted > HOLDS.3 => Does::StartsAgain,
            _ => return,
        };
        println!(
            "{:6.2} s at {:6.1} m, {:3.0} km/h: {next:?}",
            f64::from(frame) / 60.0,
            driven.station,
            driven.speed * 3.6
        );
        self.does = (next, frame);
    }

    /// Presses the keys that it wants down now, and lets the others go.
    fn presses(&mut self, game: &mut Keyed, seen: Controls, frame: u32) {
        let wants = self.wants(game, seen, frame);
        for (key, (down, wanted)) in KEYS.iter().zip(self.down.iter_mut().zip(wants)) {
            if std::mem::replace(down, wanted) != wanted {
                game.press(*key, wanted);
            }
        }
    }

    /// Which keys it wants down now.
    fn wants(&self, game: &Keyed, seen: Controls, frame: u32) -> [bool; KEYS.len()] {
        let lasted = frame - self.does.1;
        let (now, most) = (game.keys().controls.steer, reach(game.driven().speed));
        // A key goes down when the steering is short of what the bend needs, and up again when
        // it is a little over.
        let short = |held: bool, by: f32| by > if held { -0.05 } else { 0.18 } * most;
        let left = short(self.down[2], seen.steer - now) && seen.steer > 0.0;
        let right = short(self.down[3], now - seen.steer) && seen.steer < 0.0;
        let (gas, brake) = (seen.throttle > 0.25, seen.brake > 0.2);
        let tap = lasted < 6;
        match self.does.0 {
            Does::Starts => {
                let is_held = game.flow().stage == Stage::Countdown && lasted > 150;
                [
                    is_held,
                    false,
                    false,
                    false,
                    (30..36).contains(&lasted),
                    false,
                ]
            }
            Does::Drives => {
                let is_back = tap && self.tried.0 && !self.tried.1;
                [gas, brake, left, right, false, is_back]
            }
            Does::HitsTheWall => [true, false, false, true, false, false],
            Does::WaitsAtTheWall | Does::LooksAtItsTime => [false; KEYS.len()],
            Does::BrakesInTheBend => [false, true, left, right, false, false],
            Does::Stops => [false, game.driven().speed > 0.5, left, right, false, false],
            Does::StartsAgain => [false, false, false, false, tap, false],
        }
    }
}

/// Drives the route by keys and keeps them in `folder`.
pub fn drive(route: &Route, folder: &Path) -> Result<(), String> {
    let mut game = Keyed::at_the_title()?;
    game.app.world_mut().resource_mut::<InputRecorder>().start();
    let mut hand = Hand {
        route,
        seen: VecDeque::new(),
        down: [false; KEYS.len()],
        does: (Does::Starts, 0),
        tried: (false, false),
    };
    for frame in 0..MOST {
        let seen = hand.look(&game);
        hand.goes_on(&game, frame);
        let is_new = hand.does.1 == frame;
        if is_new || frame % DECIDES == 0 {
            hand.presses(&mut game, seen, frame);
        }
        game.frame();
        if hand.does.0 == Does::StartsAgain && frame - hand.does.1 > 200 {
            return keep(&mut game, route, folder);
        }
    }
    let at = game.driven().station;
    Err(format!(
        "the hand did not come to the end, only to {at:.0} m"
    ))
}

/// Writes the keys to the file, and plays them again at once for the table of what they do.
fn keep(game: &mut Keyed, route: &Route, folder: &Path) -> Result<(), String> {
    let recording = game.app.world_mut().resource_mut::<InputRecorder>().stop();
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let (frames, file) = (recording.frame_count(), folder.join("keys.json"));
    println!("{frames} frames of keys in {}", file.display());
    let written = recording.write_file(file);
    written.map_err(|error| error.to_string())?;
    let ends = game.body().0.position;
    let played = super::keys::frames(route, &[], folder, super::size())?;
    let same = played.last().is_some_and(|last| last.body.position == ends);
    println!("played again, the car ends at the same place: {same}");
    Ok(())
}
