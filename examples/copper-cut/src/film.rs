//! A film of the program, for somebody who is not at the keyboard.
//!
//! With `COPPER_FILM=<folder>` the driver that follows the right lane drives, every frame
//! is a sixtieth of a second whatever the machine needs for it, and every second frame is
//! written to the folder as a picture: 30 pictures for a second of driving. The program
//! ends a second after the car has stopped at the end of the first drive, or after the
//! station `COPPER_FILM_END`. With `COPPER_FILM_SEAT=1` the camera is in the driver's seat,
//! and with `COPPER_FILM_SIDE=1` at the right side of the car.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::path::PathBuf;
use std::time::Duration;

use vibe_engine::core::{Clock, EndRequest};
use vibe_engine::ecs::{Commands, Query, ResMut};
use vibe_engine::physics::Velocity;
use vibe_engine::prelude::*;
use vibe_engine::render::RenderCaptureRequest;

use crate::chase::Chase;
use crate::game::{Car, Keys};
use crate::road;

/// The frames of driving between two pictures.
const EVERY: u32 = 2;
/// The frames that are still filmed after the end.
const AFTER: u32 = 60;

/// The film that is being made.
#[derive(Debug, Clone)]
pub struct Film {
    /// Where the pictures go.
    folder: PathBuf,
    /// The station after which the film ends. Without one it ends with the lap.
    end: Option<f64>,
    /// The frames since the kart was there.
    frames: u32,
    /// The frames since the end.
    after: Option<u32>,
}
resource!(Film);

/// Whether a film is asked for.
#[must_use]
pub fn is_asked() -> bool {
    std::env::var_os("COPPER_FILM").is_some()
}

/// Sets the film up, when one is asked for.
pub fn set_up(app: &mut App) {
    let Some(folder) = std::env::var_os("COPPER_FILM") else {
        return;
    };
    let end = std::env::var("COPPER_FILM_END").ok();
    app.insert_resource(Film {
        folder: PathBuf::from(folder),
        end: end.and_then(|end| end.parse().ok()),
        frames: 0,
        after: None,
    });
    let mut chase = app.world_mut().resource_mut::<Chase>();
    chase.from_the_side = std::env::var_os("COPPER_FILM_SIDE").is_some();
    chase.from_the_seat = std::env::var_os("COPPER_FILM_SEAT").is_some();
    app.add_system(roll);
}

/// One frame of the film.
fn roll(
    mut film: ResMut<Film>,
    mut clock: ResMut<Clock>,
    mut keys: ResMut<Keys>,
    mut end: ResMut<EndRequest>,
    cars: Query<(&Car, &Velocity)>,
    mut commands: Commands,
) {
    clock.set_frame(Duration::from_secs(1) / 60);
    keys.autopilot = true;
    let Some((car, velocity)) = cars.iter().next() else {
        return;
    };
    let station = car.station.unwrap_or(0.0);
    // Without an end: when the car has stopped at the end of the first drive.
    let has_stopped = station > road::FIRST_DRIVE - 60.0 && velocity.linear.length() < 0.2;
    if film.after.is_none() && film.end.map_or(has_stopped, |end| station >= end) {
        film.after = Some(0);
    }
    if let Some(after) = &mut film.after {
        *after += 1;
        if *after > AFTER {
            log::info!("the film has {} pictures", film.frames / EVERY);
            end.ask();
            return;
        }
    }
    film.frames += 1;
    if film.frames.is_multiple_of(EVERY) {
        let name = format!("{:05}.png", film.frames / EVERY);
        commands.insert_resource(RenderCaptureRequest {
            path: film.folder.join(name),
            frame_index: 0,
            captured: false,
        });
    }
}
