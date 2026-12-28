//! A film of the program, for somebody who is not at the keyboard.
//!
//! With `KART_FILM=<folder>` the driver that follows the middle of the track drives, every
//! frame is a sixtieth of a second whatever the machine needs for it, and every second
//! frame is written to the folder as a picture: 30 pictures for a second of driving. The
//! program ends a second after the lap, or after the station `KART_FILM_END`. With
//! `KART_FILM_DRIFT=1` the driver drifts in the two bends that the drift is judged in, and
//! with `KART_FILM_SIDE=1` the camera is at the right side of the kart.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::path::PathBuf;
use std::time::Duration;

use vibe_engine::core::{Clock, EndRequest};
use vibe_engine::ecs::{Commands, OptionalRes, Query, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::render::{RenderCaptureRequest, RenderState};

use crate::chase::Chase;
use crate::game::{Kart, Keys};

/// The frames of driving between two pictures.
const EVERY: u32 = 2;
/// The frames that are still filmed after the end.
const AFTER: u32 = 60;

/// The film that is being made.
#[derive(Debug, Clone)]
pub struct Film {
    /// Where the pictures go.
    folder: PathBuf,
    /// Whether the driver drifts.
    drifts: bool,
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
    std::env::var_os("KART_FILM").is_some()
}

/// Sets the film up, when one is asked for.
pub fn set_up(app: &mut App) {
    let Some(folder) = std::env::var_os("KART_FILM") else {
        return;
    };
    let end = std::env::var("KART_FILM_END").ok();
    app.insert_resource(Film {
        folder: PathBuf::from(folder),
        drifts: std::env::var_os("KART_FILM_DRIFT").is_some(),
        end: end.and_then(|end| end.parse().ok()),
        frames: 0,
        after: None,
    });
    if std::env::var_os("KART_FILM_SIDE").is_some() {
        app.world_mut().resource_mut::<Chase>().from_the_side = true;
    }
    app.add_system(roll);
}

/// One frame of the film.
fn roll(
    mut film: ResMut<Film>,
    mut clock: ResMut<Clock>,
    mut keys: ResMut<Keys>,
    mut end: ResMut<EndRequest>,
    karts: Query<&Kart>,
    renderer: OptionalRes<RenderState>,
    mut commands: Commands,
) {
    clock.set_frame(Duration::from_secs(1) / 60);
    keys.autopilot = true;
    keys.drifts = film.drifts;
    let Some(kart) = karts.iter().next() else {
        return;
    };
    let is_past = |end: f64| kart.clock.is_some() && kart.station.is_some_and(|at| at >= end);
    if film.after.is_none() && film.end.map_or(kart.last_lap.is_some(), is_past) {
        film.after = Some(0);
    }
    if let Some(after) = &mut film.after {
        *after += 1;
        if *after > AFTER {
            log::info!("the film has {} pictures", film.frames / EVERY);
            if let Some(renderer) = renderer.get() {
                // What the last picture asked of the machine, to compare builds with.
                let work = renderer.frame_counts();
                let (calls, triangles) = (work.draw_calls, work.triangles);
                log::info!("the last picture: {calls} draw calls, {triangles} triangles");
            }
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
