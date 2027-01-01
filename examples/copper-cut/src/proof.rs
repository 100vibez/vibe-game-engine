//! A drive that measures itself, to see that the program runs on a computer.
//!
//! With `COPPER_PROOF=<folder>` the driver that follows the right lane drives the first
//! 420 m twice at the speed of the clock: at the medium level of the look, and, after a
//! restart, at the high one. Each drive begins in the seat and changes to the camera behind
//! the car halfway. The keys that a person has for it are pressed: Enter, P, 6, 1 and Backspace. Then
//! the three fixed eyes are drawn into the folder, and the program says how long the frames
//! took and ends.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use vibe_engine::core::{EndRequest, WindowInput};
use vibe_engine::ecs::{Commands, OptionalRes, Query, Res, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::render::RenderCaptureRequest;
use vibe_engine::renderer::QualityTier;

use crate::chase::{Chase, CHECKS};
use crate::flow::{Flow, Stage};
use crate::game::{Car, Driven, Keys};
use crate::look;
use crate::views::{self, View};

/// The frames in which everything is there before the drive begins.
const READY: u32 = 60;
/// The view changes here, and the drive ends here, in metres of the survey.
const HALF: f64 = 210.0;
const END: f64 = 415.0;
/// A picture of a fixed eye is taken in this frame after its key, when the car stands.
const SETTLED: u32 = 90;
/// The two levels, in the order of the drives.
const LEVELS: [QualityTier; 2] = [QualityTier::Medium, QualityTier::High];
/// Loading may take this time, and so may the drives: then the program ends.
const LONGEST: Duration = Duration::from_secs(110);

/// The frames of one drive.
#[derive(Debug, Default)]
pub struct Drive {
    /// Each frame: its time in milliseconds, and the station of the car.
    frames: Vec<(f32, f64)>,
}

impl Drive {
    /// Adds a frame that was drawn with the car at a station of the survey.
    pub fn add(&mut self, time: Duration, station: f64) {
        self.frames.push((time.as_secs_f32() * 1000.0, station));
    }

    /// What a person reads of it.
    #[must_use]
    pub fn report(&self, name: &str) -> String {
        let mut times: Vec<f32> = self.frames.iter().map(|(time, _)| *time).collect();
        times.sort_by(f32::total_cmp);
        let at = |part: f64| {
            let last = times.len().saturating_sub(1) as f64;
            times.get((last * part) as usize).copied().unwrap_or(0.0)
        };
        let worst = self.frames.iter().max_by(|a, b| a.0.total_cmp(&b.0));
        let (worst, station) = worst.copied().unwrap_or_default();
        let late = |limit: f32| times.iter().filter(|time| **time > limit).count();
        format!(
            "{name}: {} frames, typical {:.1} ms, 1 of 100 over {:.1} ms, worst {worst:.1} ms \
             at station {station:.0}, {} over 17.5 ms, {} over 34 ms",
            times.len(),
            at(0.5),
            at(0.99),
            late(17.5),
            late(34.0),
        )
    }
}

/// The run that is measured.
#[derive(Debug)]
pub struct Proof {
    folder: PathBuf,
    began: Instant,
    last: Instant,
    ready: u32,
    /// Which of the two drives runs; 2 when the fixed eyes are drawn.
    turn: usize,
    /// The frames of each drive, from the seat and from behind.
    drives: [[Drive; 2]; 2],
    /// The frames since the drives ended.
    after: u32,
    /// The key that was pressed in the frame before.
    held: Option<KeyCode>,
}
resource!(Proof);

impl Proof {
    /// A run that has not begun, with its pictures in a folder.
    fn into_folder(folder: PathBuf) -> Self {
        Self {
            folder,
            began: Instant::now(),
            last: Instant::now(),
            ready: 0,
            turn: 0,
            drives: Default::default(),
            after: 0,
            held: None,
        }
    }

    /// Counts a frame in which everything is there, or not, and says whether the drives begin
    /// now. The time to load is not taken from theirs.
    fn gets_ready(&mut self, is_there: bool, now: Instant) -> bool {
        self.ready = if is_there { self.ready + 1 } else { 0 };
        let begins = self.ready == READY;
        if begins {
            self.began = now;
        }
        begins
    }

    /// Whether the second drive has not begun: the station is read in the fixed step, so on
    /// a fast screen it is still that of the end for some frames after the restart.
    fn waits_for_the_start(&self, station: f64) -> bool {
        let has_begun = self.drives[self.turn].iter().any(|d| !d.frames.is_empty());
        self.turn > 0 && !has_begun && station > HALF
    }

    /// Adds a frame of the drive. At its end the next one begins: gives its level, if there is
    /// one more.
    fn drives_on(&mut self, frame: Duration, chase: &Chase, station: f64) -> Option<QualityTier> {
        let view = usize::from(!chase.from_the_seat());
        self.drives[self.turn][view].add(frame, station);
        if station <= END {
            return None;
        }
        self.turn += 1;
        LEVELS.get(self.turn).copied()
    }
}

/// Whether the measured drive is asked for.
#[must_use]
pub fn is_asked() -> bool {
    std::env::var_os("COPPER_PROOF").is_some()
}

/// Adds the measured drive when it is asked for.
pub struct ProofPlugin;

impl Plugin for ProofPlugin {
    fn build(&self, app: &mut App) {
        let Some(folder) = std::env::var_os("COPPER_PROOF") else {
            return;
        };
        app.insert_resource(Proof::into_folder(folder.into()));
        // The sound is made as in a drive, and nobody has to hear it.
        app.insert_resource(AudioVolumes {
            master: 0.0,
            ..Default::default()
        });
        // After the keys of the window: they forget what was pressed before them.
        app.add_system_in(Phase::Input, run.after(WindowInput));
    }
}

/// One frame of the measured drive.
fn run(
    mut proof: ResMut<Proof>,
    mut keyboard: ResMut<Keyboard>,
    mut state: (ResMut<EndRequest>, ResMut<RenderConfigResource>),
    (mut keys, chase, driven, flow): (ResMut<Keys>, Res<Chase>, Res<Driven>, Res<Flow>),
    queue: OptionalRes<AssetQueue>,
    cars: Query<&Car>,
    mut commands: Commands,
) {
    let now = Instant::now();
    let frame = now.duration_since(std::mem::replace(&mut proof.last, now));
    keys.check = None;
    if let Some(key) = proof.held.take() {
        keyboard.process_key_event(key, false);
        return;
    }
    let is_late = now.duration_since(proof.began) > LONGEST;
    if is_late || proof.after > SETTLED * CHECKS.len() as u32 {
        finish(&proof, &mut state.0);
        return;
    }
    if proof.ready < READY {
        let is_there = queue.get().is_none_or(AssetQueue::is_idle) && !cars.is_empty();
        if proof.gets_ready(is_there, now) {
            state.1.set(look::render_config_at(LEVELS[0]));
        }
        return;
    }
    let mut press = |proof: &mut Proof, key| {
        keyboard.process_key_event(key, true);
        proof.held = Some(key);
    };
    if proof.turn == LEVELS.len() {
        if keys.autopilot {
            press(&mut proof, KeyCode::P);
            return;
        }
        let (check, picture) = still(&mut proof);
        keys.check = check;
        if let Some(picture) = picture {
            commands.insert_resource(picture);
        }
        return;
    }
    if proof.waits_for_the_start(driven.station) {
        return;
    }
    if let Some(key) = wanted(&flow, &keys, &chase, driven.station) {
        log::info!("{key:?} is pressed at station {:.0}", driven.station);
        press(&mut proof, key);
        return;
    }
    if let Some(level) = proof.drives_on(frame, &chase, driven.station) {
        state.1.set(look::render_config_at(level));
        press(&mut proof, KeyCode::Backspace);
    }
}

/// The key that the drive needs now: Enter until the title is gone, P until the driver
/// drives, and 6 for the seat or 1 for behind until the view is that of the station. The title lets nobody drive.
fn wanted(flow: &Flow, keys: &Keys, chase: &Chase, station: f64) -> Option<KeyCode> {
    if flow.stage != Stage::Driving {
        return Some(KeyCode::Enter);
    }
    if !keys.autopilot {
        return Some(KeyCode::P);
    }
    let view = if station < HALF {
        View::Seat
    } else {
        View::Near
    };
    (chase.view() != view).then_some(views::KEYS[view.number()])
}

/// One frame of the fixed eyes: the next one, or its picture. The car stands there.
fn still(proof: &mut Proof) -> (Option<usize>, Option<RenderCaptureRequest>) {
    let (eye, frame) = (proof.after / SETTLED, proof.after % SETTLED);
    proof.after += 1;
    let Some(check) = CHECKS.get(eye as usize) else {
        return (None, None);
    };
    let picture = RenderCaptureRequest {
        path: proof.folder.join(format!("{}.png", check.name)),
        frame_index: 0,
        captured: false,
    };
    (
        (frame == 0).then_some(eye as usize),
        (frame == SETTLED - 5).then_some(picture),
    )
}

/// Says how long the frames took and ends the program.
fn finish(proof: &Proof, end: &mut EndRequest) {
    for (drive, level) in proof.drives.iter().zip(LEVELS) {
        for (part, view) in drive.iter().zip(["from the seat", "from behind"]) {
            log::info!("{}", part.report(&format!("{level:?}, {view}")));
        }
    }
    end.ask();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{flow, game, screen};
    use vibe_engine::core::CorePlugin;
    use vibe_engine::input::InputPlugin;

    /// Where the car is. The game reads its station from that in the fixed step only.
    #[derive(Debug, Default)]
    struct Place {
        station: f64,
        frame: u32,
    }
    resource!(Place);

    /// Moves the car as the game does with these keys, 3 m in a frame, on a screen that is
    /// four times as fast as the fixed step.
    fn pretend(keys: Res<Keys>, mut place: ResMut<Place>, mut driven: ResMut<Driven>) {
        if keys.back_to_start {
            place.station = 2.5;
        } else if keys.autopilot {
            place.station += 3.0;
        }
        place.frame += 1;
        if place.frame.is_multiple_of(4) {
            driven.station = place.station;
        }
    }

    #[test]
    fn the_measured_drive_presses_its_keys_and_goes_through_both_drives_and_the_eyes() {
        let mut app = App::new();
        app.add_plugin(CorePlugin);
        app.add_plugin(InputPlugin);
        app.insert_resource(Keys::default());
        app.insert_resource(crate::gamepad::Before::default());
        app.insert_resource(Chase::default());
        // A car that stands on its wheels: the title waits for that.
        app.insert_resource(Driven {
            loads: [3000.0; 4],
            ..Default::default()
        });
        // No countdown, as `flow::set_up` has it for this drive.
        app.insert_resource(Flow::on(None, Duration::ZERO));
        app.insert_resource(Place::default());
        app.insert_resource(screen::Block {
            speed: true,
            numbers: false,
            parked: false,
        });
        app.insert_resource(RenderConfigResource::default());
        app.insert_resource(EndRequest::default());
        app.insert_resource(Proof::into_folder(PathBuf::from("nowhere")));
        app.world_mut().spawn((Car::default(),));
        app.add_system_in(Phase::Input, run.after(WindowInput));
        app.add_system(game::read_keys);
        app.add_system(flow::run.after(game::read_keys));
        app.add_system(pretend.after(flow::run));
        for _ in 0..1000 {
            app.update();
        }
        let proof = app.world().resource::<Proof>();
        for drive in proof.drives.iter().flatten() {
            assert!(drive.frames.len() > 40, "{} frames", drive.frames.len());
            assert!(drive.frames.len() < 90, "{} frames", drive.frames.len());
        }
        // The second drive began at the start again, and the eyes came after it.
        assert!(proof.drives[1][0].frames[0].1 < 20.0);
        assert!(proof.after > SETTLED * 3);
        assert!(!app.world().resource::<Keys>().autopilot);
        assert!(app.world().resource::<EndRequest>().is_asked());
    }

    #[test]
    fn the_report_names_the_worst_frame_and_where_it_was() {
        let mut drive = Drive::default();
        drive.frames.extend((0..99).map(|at| (16.0, f64::from(at))));
        drive.frames.push((40.0, 118.2));
        let report = drive.report("test");
        assert!(report.contains("typical 16.0 ms"), "{report}");
        assert!(report.contains("worst 40.0 ms at station 118"), "{report}");
        assert!(report.contains("1 over 34 ms"), "{report}");
        // A drive without a frame has a report too.
        assert!(Drive::default().report("none").contains("0 frames"));
    }
}
