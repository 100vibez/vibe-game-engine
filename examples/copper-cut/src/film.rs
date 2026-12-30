//! A film of the program, for somebody who is not at the keyboard.
//!
//! With `COPPER_FILM=<folder>` the driver that follows the right lane drives the proof run
//! of the design, every frame is a sixtieth of a second whatever the machine needs for it,
//! and every second frame is written to the folder as a picture: 30 pictures for a second
//! of driving, and `places.csv` beside them has the station of each picture. The program
//! ends a second after the car has stopped on the straight, or after the station of the
//! survey `COPPER_FILM_END`. The camera is behind the car; with `COPPER_FILM_SEAT=1` it is
//! in the driver's seat, and with `COPPER_FILM_SIDE=1` at the right side of the car.
//!
//! With `COPPER_CHECKS=<folder>` the program writes the three pictures of the fixed eyes
//! of the design, `A.png`, `C.png` and `B.png`, with the car standing at each, and ends.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::path::PathBuf;
use std::time::Duration;

use vibe_engine::core::{Clock, EndRequest};
use vibe_engine::ecs::{Commands, OptionalRes, Query, Res, ResMut};
use vibe_engine::physics::Velocity;
use vibe_engine::prelude::*;
use vibe_engine::render::RenderCaptureRequest;

use crate::chase::{Chase, CHECKS};
use crate::game::{Car, Driven, Keys};
use crate::road;
use crate::route::Route;
use crate::views::View;

/// The frames of driving between two pictures.
const EVERY: u32 = 2;
/// The frames that are still filmed after the end.
const AFTER: u32 = 60;

/// The film that is being made.
#[derive(Debug, Clone)]
pub struct Film {
    /// Where the pictures go.
    folder: PathBuf,
    /// The station of the survey after which the film ends. Without one it ends when the
    /// car has stopped on the straight.
    end: Option<f64>,
    /// The frames since the car was there.
    frames: u32,
    /// The frames since the end.
    after: Option<u32>,
    /// The frames in which everything was read.
    ready: u32,
    /// For each picture its number, the station of the survey and the speed in km/h.
    places: String,
}
resource!(Film);

/// The frames that a car stands at a fixed eye before its picture is taken: its springs
/// have settled, and the picture has its shadows.
const SETTLES: u32 = 150;

/// The frames without work on models and pictures before a film begins: while the engine
/// still reads them it draws no scene, and keeps no picture.
const READY: u32 = 30;

/// Counts the frames in which every model and picture is in the scene, and says whether
/// they are enough to begin.
pub(crate) fn is_ready(ready: &mut u32, queue: &OptionalRes<AssetQueue>) -> bool {
    let idle = queue.get().is_none_or(AssetQueue::is_idle);
    *ready = if idle { (*ready + 1).min(READY) } else { 0 };
    *ready >= READY
}

/// The pictures of the fixed eyes that are being made.
#[derive(Debug, Clone)]
pub struct Checks {
    /// Where the pictures go.
    folder: PathBuf,
    /// The frames since the program began.
    frames: u32,
    /// The frames in which everything was read.
    ready: u32,
}
resource!(Checks);

/// Whether a film or the pictures of the fixed eyes are asked for.
#[must_use]
pub fn is_asked() -> bool {
    std::env::var_os("COPPER_FILM").is_some()
        || std::env::var_os("COPPER_CHECKS").is_some()
        || crate::arches::is_asked()
}

/// The view of a film: the number that `COPPER_FILM_VIEW` gives, as the key has it, or the
/// seat with `COPPER_FILM_SEAT`. Else the first one behind the car.
pub(crate) fn asked_view() -> View {
    let number = std::env::var("COPPER_FILM_VIEW").ok();
    let number = number.and_then(|number| number.parse::<usize>().ok());
    let asked = number.and_then(|number| View::ROUND.get(number.checked_sub(1)?));
    let is_seat = std::env::var_os("COPPER_FILM_SEAT").is_some();
    let other = if is_seat { View::Seat } else { View::Near };
    asked.copied().unwrap_or(other)
}

/// Sets the film up, when one is asked for.
pub fn set_up(app: &mut App) {
    crate::arches::set_up(app);
    if let Some(folder) = std::env::var_os("COPPER_CHECKS") {
        app.insert_resource(Checks {
            folder: PathBuf::from(folder),
            frames: 0,
            ready: 0,
        });
        app.add_system(check);
        return;
    }
    let Some(folder) = std::env::var_os("COPPER_FILM") else {
        return;
    };
    let end = std::env::var("COPPER_FILM_END").ok();
    app.insert_resource(Film {
        folder: PathBuf::from(folder),
        end: end.and_then(|end| end.parse().ok()),
        frames: 0,
        after: None,
        ready: 0,
        places: String::from("picture,station,km/h\n"),
    });
    let mut chase = app.world_mut().resource_mut::<Chase>();
    chase.from_the_side = std::env::var_os("COPPER_FILM_SIDE").is_some();
    chase.choose(asked_view());
    app.add_system(roll);
}

/// One frame of the pictures of the fixed eyes: the car is put at each in turn, stands
/// until it has settled, and its picture is taken.
fn check(
    mut checks: ResMut<Checks>,
    mut clock: ResMut<Clock>,
    mut keys: ResMut<Keys>,
    mut end: ResMut<EndRequest>,
    queue: OptionalRes<AssetQueue>,
    cars: Query<&Car>,
    mut commands: Commands,
) {
    clock.set_frame(Duration::from_secs(1) / 60);
    keys.check = None;
    if cars.iter().next().is_none() || !is_ready(&mut checks.ready, &queue) {
        return;
    }
    let (turn, frame) = (checks.frames / SETTLES, checks.frames % SETTLES);
    checks.frames += 1;
    let Some(check) = CHECKS.get(turn as usize) else {
        end.ask();
        return;
    };
    if frame == 0 {
        keys.check = Some(turn as usize);
    } else if frame == SETTLES - 2 {
        commands.insert_resource(RenderCaptureRequest {
            path: checks.folder.join(format!("{}.png", check.name)),
            frame_index: 0,
            captured: false,
        });
    }
}

/// One frame of the film.
fn roll(
    mut film: ResMut<Film>,
    mut clock: ResMut<Clock>,
    mut keys: ResMut<Keys>,
    mut end: ResMut<EndRequest>,
    (driven, route): (Res<Driven>, OptionalRes<Route>),
    queue: OptionalRes<AssetQueue>,
    cars: Query<(&Car, &Velocity)>,
    mut commands: Commands,
) {
    clock.set_frame(Duration::from_secs(1) / 60);
    if !is_ready(&mut film.ready, &queue) {
        return;
    }
    keys.autopilot = true;
    let Some((_, velocity)) = cars.iter().next() else {
        return;
    };
    let station = driven.station;
    // Without an end: when the car has stopped after the first drive, or near the end of a
    // route.
    let last = route.get().map_or(road::FIRST_DRIVE, |on| on.end - 30.0);
    let has_stopped = station > last && velocity.linear.length() < 0.05;
    if film.after.is_none() && film.end.map_or(has_stopped, |end| station >= end) {
        film.after = Some(0);
    }
    if let Some(after) = &mut film.after {
        *after += 1;
        if *after > AFTER {
            log::info!("the film has {} pictures", film.frames / EVERY);
            if let Err(error) = std::fs::write(film.folder.join("places.csv"), &film.places) {
                log::warn!("the places of the pictures are not written: {error}");
            }
            end.ask();
            return;
        }
    }
    film.frames += 1;
    if film.frames.is_multiple_of(EVERY) {
        let number = film.frames / EVERY;
        let speed = velocity.linear.length() * 3.6;
        film.places += &format!("{number},{station:.1},{speed:.0}\n");
        let name = format!("{number:05}.png");
        commands.insert_resource(RenderCaptureRequest {
            path: film.folder.join(name),
            frame_index: 0,
            captured: false,
        });
    }
}
