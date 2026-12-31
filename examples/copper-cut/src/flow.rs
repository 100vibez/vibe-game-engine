//! The start, the clock and the finish of a drive: the title, a countdown of three, the time
//! of the run, a finish line at one station, the best time of the sitting, again, and a
//! pause.
//!
//! All of it is plain text. The engine holds the time while the drive is paused, so the car,
//! the clock and what moves in the picture stand still together.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::time::Duration;

use vibe_engine::core::Clock;
use vibe_engine::ecs::{Commands, OptionalRes, Query, Res, ResMut, SystemOrder};
use vibe_engine::prelude::*;
use vibe_engine::render::{DisplayScale, ScreenSize};

use crate::chase::Chase;
use crate::driving::Controls;
use crate::game::{Driven, Keys};
use crate::road::FIRST_DRIVE;
use crate::screen::{self, Block};

/// Over this speed the driver who has passed the finish is told to brake, in m/s.
const ROLLS: f32 = 0.3;
/// How far after the finish of the first drive the car is stopped for its driver, in metres:
/// the road ends there and has no barrier.
const TOO_FAR: f64 = 65.0;
/// How far before the barrier at the end of a route its finish line is, in metres: room to
/// stop from any speed that a car has there.
const ROOM: f64 = 90.0;
/// From this far before the finish on, the way to it is written, in metres.
const NEAR: f64 = 300.0;
/// How long the countdown takes, and how long the word after it stands.
const COUNTDOWN: Duration = Duration::from_secs(3);
const GO: Duration = Duration::from_millis(900);
/// The keys of the title, and under them those that a driver finds no other way.
const KEYS: (&str, &str) = (
    "W  throttle      S  brake      A D  steering      C V  views      Enter  start",
    "R  back on the road      Backspace  to the start      Esc  pause      1 to 6  each view      \
     Q E or mouse held  look around",
);
/// The ivory and the copper of the letters, and the charcoal around them.
const COLOURS: (Vec4, Vec4, Vec4) = (
    Vec4::new(0.95, 0.92, 0.84, 1.0),
    Vec4::new(0.85, 0.47, 0.26, 1.0),
    Vec4::new(0.07, 0.07, 0.08, 0.84),
);

/// Where the drive is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    /// The title: the car stands, and Enter starts.
    #[default]
    Title,
    /// Three, two, one: the car is held.
    Countdown,
    /// The run: the clock goes.
    Driving,
    /// The car has passed the finish: the clock stands. Enter drives again.
    Finished,
}

/// What a person asks for in a frame, and who drives.
#[derive(Debug, Clone, Copy, Default)]
struct Asks {
    /// Enter: start, go on, or again.
    enter: bool,
    /// Escape: pause, or go on.
    pause: bool,
    /// Backspace: to the start, for a new run.
    restart: bool,
    /// The program drives and not the person.
    by_program: bool,
}

/// The run and the times of the sitting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flow {
    /// Where the drive is.
    pub stage: Stage,
    /// Whether the drive is paused.
    pub is_paused: bool,
    /// How long a countdown takes. A drive that measures the program has none.
    pub countdown: Duration,
    /// What is left of the countdown.
    left: Duration,
    /// The time of this run: what its clock shows.
    pub time: Duration,
    /// The best time of the sitting.
    pub best: Option<Duration>,
    /// Whether the program drove a part of this run. Such a run is no best time.
    pub by_program: bool,
    /// The station at which the road ends, where it is not that of the first drive: the
    /// barrier at the end of the route of a pack.
    pub end: Option<f64>,
}
resource!(Flow);

impl Default for Flow {
    fn default() -> Self {
        Self {
            stage: Stage::Title,
            is_paused: false,
            countdown: COUNTDOWN,
            left: Duration::ZERO,
            time: Duration::ZERO,
            best: None,
            by_program: false,
            end: None,
        }
    }
}

impl Flow {
    /// The title of a drive whose road ends at `end`, where it is not that of the first
    /// drive. `countdown` is how long each run is counted down.
    #[must_use]
    pub fn on(end: Option<f64>, countdown: Duration) -> Self {
        Self {
            countdown,
            end,
            ..Self::default()
        }
    }

    /// The station of the finish line.
    #[must_use]
    pub fn finish(&self) -> f64 {
        self.end.map_or(FIRST_DRIVE, |end| end - ROOM)
    }

    /// The station from which the car is stopped for its driver.
    fn too_far(&self) -> f64 {
        self.end.unwrap_or(FIRST_DRIVE) + TOO_FAR
    }

    /// Begins a run with its countdown.
    fn begin(&mut self) {
        self.stage = Stage::Countdown;
        self.is_paused = false;
        self.left = self.countdown;
        self.time = Duration::ZERO;
        self.by_program = false;
    }

    /// One frame that is `passed` long, with the car at a station. Returns whether the car
    /// goes to the start.
    fn advance(&mut self, asks: Asks, station: f64, passed: Duration) -> bool {
        if self.stage == Stage::Title {
            if asks.enter {
                self.begin();
            }
            return false;
        }
        if asks.restart || (self.stage == Stage::Finished && asks.enter) {
            self.begin();
            return true;
        }
        if self.is_paused {
            self.is_paused = !(asks.enter || asks.pause);
            return false;
        }
        match self.stage {
            Stage::Countdown | Stage::Driving if asks.pause => self.is_paused = true,
            Stage::Countdown => {
                self.left = self.left.saturating_sub(passed);
                if self.left.is_zero() {
                    self.stage = Stage::Driving;
                }
            }
            Stage::Driving => {
                self.time += passed;
                self.by_program |= asks.by_program;
                if station >= self.finish() {
                    self.arrive();
                }
            }
            Stage::Title | Stage::Finished => {}
        }
        false
    }

    /// Stops the clock at the finish, and keeps the time when it is the best.
    fn arrive(&mut self) {
        self.stage = Stage::Finished;
        if !self.by_program {
            let best = self.best.map_or(self.time, |best| best.min(self.time));
            self.best = Some(best);
        }
    }

    /// Whether the car is held: nobody drives it.
    fn holds(&self) -> bool {
        self.is_paused || matches!(self.stage, Stage::Title | Stage::Countdown)
    }
}

/// A time as a clock writes it, in minutes, seconds and `digits` more: 1:02.3.
#[must_use]
pub fn clock(time: Duration, digits: usize) -> String {
    let parts = 10_u128.pow(digits as u32);
    // Cut and not rounded, so that no clock shows a time that has not passed.
    let all = time.as_nanos() * parts / 1_000_000_000;
    let (seconds, rest) = (all / parts, all % parts);
    let (minutes, seconds) = (seconds / 60, seconds % 60);
    format!("{minutes}:{seconds:02}.{rest:0digits$}")
}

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

/// Adds the start and the finish to a game that a person drives. The road ends at `end`,
/// where it is not that of the first drive.
pub fn set_up(app: &mut App, end: Option<f64>) {
    // A drive that measures the program is not counted down.
    let is_measured = crate::proof::is_asked();
    let countdown = if is_measured {
        Duration::ZERO
    } else {
        COUNTDOWN
    };
    app.insert_resource(Flow::on(end, countdown));
    app.add_startup_system(make);
    // It changes what the keys ask for, and the car is put where they say in the next frame.
    app.add_system(run.after(crate::game::read_keys));
    app.add_system(fit);
}

/// The texts, with the size of the type and the place of each in a picture 1080 high.
const PLACES: [(Line, f32, ScreenPlace, [f32; 2]); 5] = [
    (Line::Name, 84.0, ScreenPlace::Center, [0.0, -70.0]),
    (Line::Keys, 26.0, ScreenPlace::Center, [0.0, 40.0]),
    (Line::More, 22.0, ScreenPlace::Center, [0.0, 84.0]),
    (Line::Clock, 44.0, ScreenPlace::Top, [0.0, 34.0]),
    (Line::Strip, 34.0, ScreenPlace::BottomLeft, [47.0, -62.0]),
];

fn make(mut commands: Commands) {
    for (line, _, place, offset) in PLACES {
        commands.spawn((line, TextOnScreen::new("").at(place, offset)));
    }
}

/// Gives the texts their sizes and places for the height of the picture.
fn fit(
    screen: (OptionalRes<ScreenSize>, OptionalRes<DisplayScale>),
    mut texts: Query<(&Line, &mut TextOnScreen)>,
) {
    let unit = screen::unit(screen.0.get(), screen.1.get());
    for (line, mut text) in &mut texts {
        for (_, size, _, offset) in PLACES.iter().filter(|place| place.0 == *line) {
            let colour = if *line == Line::Name {
                COLOURS.1
            } else {
                COLOURS.0
            };
            let look = TextLook::new(size * unit)
                .with_color(colour)
                .with_outline(3.0 * unit, COLOURS.2);
            let offset = offset.map(|away| away * unit);
            if text.look != look || text.offset != offset {
                (text.look, text.offset) = (look, offset);
            }
        }
    }
}

/// What stands in the middle: the large line, and the two under it.
fn middle(flow: &Flow) -> [String; 3] {
    let lines = |large: &str, under: &str, more: &str| [large, under, more].map(str::to_owned);
    if flow.is_paused {
        return lines("Paused", "Enter  go on      Backspace  to the start", "");
    }
    match flow.stage {
        Stage::Title => lines("The Copper Cut", KEYS.0, KEYS.1),
        Stage::Countdown => {
            let seconds = flow.left.as_secs_f32().ceil();
            lines(&format!("{seconds:.0}"), "", "")
        }
        Stage::Driving if flow.time < GO => lines("Go", "", ""),
        Stage::Driving => lines("", "", ""),
        Stage::Finished => {
            let worth = match flow.best {
                _ if flow.by_program => "Driven by the program: not counted".to_owned(),
                Some(best) if best < flow.time => {
                    format!("Best of this sitting  {}", clock(best, 2))
                }
                _ => "Best of this sitting".to_owned(),
            };
            lines(&clock(flow.time, 2), &worth, "Enter  drive again")
        }
    }
}

/// What stands at the lower left: what the driver has to know now.
fn strip(flow: &Flow, is_ready: bool, station: f64, speed: f32) -> String {
    let way = flow.finish() - station;
    match flow.stage {
        Stage::Title if !is_ready => "The road is being loaded".to_owned(),
        Stage::Driving if !flow.is_paused && way < NEAR => format!("Finish in {way:.0} m"),
        Stage::Finished if speed > ROLLS => "Brake".to_owned(),
        _ => String::new(),
    }
}

/// One frame of the start and the finish. It runs after the keys are read, and changes what
/// they ask for.
pub fn run(
    time: Res<Time>,
    keyboard: Res<Keyboard>,
    seen: (Res<Driven>, OptionalRes<AssetQueue>, Res<Chase>),
    mut flow: ResMut<Flow>,
    mut keys: ResMut<Keys>,
    mut engine: (ResMut<Block>, ResMut<Clock>),
    mut texts: Query<(&Line, &mut TextOnScreen)>,
) {
    let driven = &seen.0;
    // The drive starts when the road and the car are read and the car stands on it.
    let is_ready = seen.1.get().is_none_or(AssetQueue::is_idle) && driven.loads[0] > 0.0;
    let asks = Asks {
        enter: keyboard.just_pressed(KeyCode::Enter) && is_ready,
        pause: keyboard.just_pressed(KeyCode::Escape),
        restart: keys.back_to_start,
        by_program: keys.autopilot,
    };
    keys.back_to_start = flow.advance(asks, driven.station, time.delta());
    engine.1.hold(flow.is_paused);
    if flow.holds() {
        keys.controls = Controls::default();
        keys.back_on_road = false;
        keys.autopilot &= flow.is_paused;
    } else if driven.station >= flow.too_far() {
        keys.autopilot = false;
        keys.controls = Controls {
            brake: if driven.speed > ROLLS { 1.0 } else { 0.0 },
            ..Controls::default()
        };
    }
    engine.0.parked = matches!(flow.stage, Stage::Title);
    let [name, under, more] = middle(&flow);
    let running = match flow.stage {
        Stage::Countdown | Stage::Driving => clock(flow.time, 1),
        Stage::Title | Stage::Finished => String::new(),
    };
    let strip = strip(&flow, is_ready, driven.station, driven.speed);
    let hidden = seen.2.fixed.is_some();
    for (written, mut text) in &mut texts {
        let wanted = match written {
            _ if hidden => "",
            Line::Name => &name,
            Line::Keys => &under,
            Line::More => &more,
            Line::Clock => &running,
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

    /// A sixtieth of a second.
    const FRAME: Duration = Duration::from_nanos(16_666_667);
    const NOTHING: Asks = Asks {
        enter: false,
        pause: false,
        restart: false,
        by_program: false,
    };
    const ENTER: Asks = Asks {
        enter: true,
        ..NOTHING
    };
    const ESCAPE: Asks = Asks {
        pause: true,
        ..NOTHING
    };

    /// So many frames with the car at a station.
    fn frames(flow: &mut Flow, count: usize, station: f64) {
        for _ in 0..count {
            assert!(!flow.advance(NOTHING, station, FRAME));
        }
    }

    /// A drive on a route that ends at 1288 m, after its countdown.
    fn begun() -> Flow {
        let mut flow = Flow {
            end: Some(1288.0),
            ..Flow::default()
        };
        flow.advance(ENTER, 0.0, FRAME);
        frames(&mut flow, 180, 0.0);
        assert_eq!((flow.stage, flow.time), (Stage::Driving, Duration::ZERO));
        flow
    }

    #[test]
    fn a_run_counts_down_from_three_and_the_car_is_held_until_go() {
        let mut flow = Flow::default();
        assert!(flow.holds());
        flow.advance(ENTER, 0.0, FRAME);
        for number in ["3", "2", "1"] {
            assert_eq!(middle(&flow)[0], number);
            assert!(flow.holds() && flow.stage == Stage::Countdown);
            frames(&mut flow, 60, 0.0);
        }
        assert_eq!(middle(&flow)[0], "Go");
        assert!(!flow.holds());
    }

    #[test]
    fn the_clock_stops_at_the_finish_line_and_the_best_time_is_kept() {
        let mut flow = begun();
        assert!((flow.finish() - 1198.0).abs() < 1.0e-9);
        frames(&mut flow, 3600, 600.0);
        flow.advance(NOTHING, 1198.0, FRAME);
        assert_eq!(flow.stage, Stage::Finished);
        let first = flow.time;
        assert_eq!(clock(first, 1), "1:00.0");
        // It stands from there on, and Enter goes to the start.
        frames(&mut flow, 100, 1220.0);
        assert_eq!(flow.time, first);
        assert!(flow.advance(ENTER, 1220.0, FRAME));
        assert_eq!((flow.stage, flow.best), (Stage::Countdown, Some(first)));
        // A slower run does not take the place of the best one, a faster one does.
        frames(&mut flow, 180 + 4000, 600.0);
        flow.advance(NOTHING, 1198.0, FRAME);
        assert_eq!(flow.best, Some(first));
        assert!(middle(&flow)[1].ends_with(&clock(first, 2)));
        flow.advance(ENTER, 1220.0, FRAME);
        frames(&mut flow, 180 + 3000, 600.0);
        flow.advance(NOTHING, 1198.0, FRAME);
        assert!(flow.best == Some(flow.time) && flow.time < first);
    }

    #[test]
    fn a_run_that_the_program_drove_is_no_best_time() {
        let mut flow = begun();
        let helped = Asks {
            by_program: true,
            ..NOTHING
        };
        flow.advance(helped, 600.0, FRAME);
        flow.advance(NOTHING, 1200.0, FRAME);
        assert_eq!((flow.stage, flow.best), (Stage::Finished, None));
    }

    #[test]
    fn a_pause_stops_the_clock_and_goes_on_where_it_was() {
        let mut flow = begun();
        frames(&mut flow, 60, 100.0);
        let before = flow.time;
        flow.advance(ESCAPE, 100.0, FRAME);
        frames(&mut flow, 600, 100.0);
        assert!(flow.is_paused && flow.holds());
        assert_eq!((flow.time, flow.stage), (before, Stage::Driving));
        flow.advance(ENTER, 100.0, FRAME);
        frames(&mut flow, 1, 100.0);
        assert_eq!(flow.time, before + FRAME);
        // From a pause the start can be asked for too.
        flow.advance(ESCAPE, 100.0, FRAME);
        let restart = Asks {
            restart: true,
            ..NOTHING
        };
        assert!(flow.advance(restart, 100.0, FRAME));
        assert!(!flow.is_paused && flow.stage == Stage::Countdown);
    }

    #[test]
    fn a_clock_shows_minutes_seconds_and_parts_that_have_passed() {
        assert_eq!(clock(Duration::from_millis(62_349), 2), "1:02.34");
        assert_eq!(clock(Duration::from_millis(59_999), 1), "0:59.9");
        assert_eq!(clock(Duration::ZERO, 1), "0:00.0");
    }
}
