//! How long a frame takes while the car drives: for somebody who wants the number.
//!
//! With `COPPER_PACE=1` the driver that follows the right lane drives the proof run with
//! the clock of the machine, and no picture is written. The program ends when the car has
//! stopped after 420 m, and logs the times between its frames: the middle one, the one
//! that 99 of 100 frames are under, the longest, and how many took longer than a frame of
//! a 60 Hz display. With `COPPER_FILM_SEAT=1` the camera is in the driver's seat.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::time::Instant;

use vibe_engine::core::EndRequest;
use vibe_engine::ecs::{OptionalRes, Res, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::render::RenderState;

use crate::chase::Chase;
use crate::game::{Driven, Keys};
use crate::road;

/// A frame of a 60 Hz display and a tenth more, in milliseconds.
const LATE: f32 = 1000.0 / 60.0 * 1.1;
/// The frames without work on models and pictures before the drive begins.
const READY: u32 = 30;

/// The times that are being taken.
#[derive(Debug, Clone, Default)]
pub struct Pace {
    /// When the last frame was, and the milliseconds between the frames so far.
    last: Option<Instant>,
    frames: Vec<f32>,
    /// The frames in which everything was read.
    ready: u32,
}
resource!(Pace);

/// Whether the times are asked for.
#[must_use]
pub fn is_asked() -> bool {
    std::env::var_os("COPPER_PACE").is_some()
}

/// Sets the measuring up, when it is asked for.
pub fn set_up(app: &mut App) {
    if !is_asked() {
        return;
    }
    app.insert_resource(Pace::default());
    let mut chase = app.world_mut().resource_mut::<Chase>();
    chase.from_the_seat = std::env::var_os("COPPER_FILM_SEAT").is_some();
    app.add_system(time);
}

/// The time of the frame at a part of the frames, the shortest first.
fn at(sorted: &[f32], part: f32) -> f32 {
    let index = ((sorted.len() - 1) as f32 * part).round() as usize;
    sorted[index.min(sorted.len() - 1)]
}

/// One frame.
fn time(
    mut pace: ResMut<Pace>,
    mut keys: ResMut<Keys>,
    mut end: ResMut<EndRequest>,
    driven: Res<Driven>,
    seen: (OptionalRes<AssetQueue>, OptionalRes<RenderState>),
) {
    let idle = seen.0.get().is_none_or(AssetQueue::is_idle);
    pace.ready = if idle { (pace.ready + 1).min(READY) } else { 0 };
    if pace.ready < READY || driven.loads[0] <= 0.0 {
        return;
    }
    keys.autopilot = true;
    let now = Instant::now();
    if let Some(last) = pace.last.replace(now) {
        pace.frames.push((now - last).as_secs_f32() * 1000.0);
    }
    let has_stopped = driven.station > road::FIRST_DRIVE && driven.speed.abs() < 0.05;
    if !has_stopped || pace.frames.is_empty() {
        return;
    }
    let mut sorted = pace.frames.clone();
    sorted.sort_by(f32::total_cmp);
    let late = sorted.iter().filter(|frame| **frame > LATE).count();
    log::info!(
        "{} frames of the drive: the middle one {:.1} ms, 99 of 100 under {:.1} ms, the longest {:.1} ms, {late} longer than {LATE:.1} ms",
        sorted.len(),
        at(&sorted, 0.5),
        at(&sorted, 0.99),
        at(&sorted, 1.0),
    );
    if let Some(state) = seen.1.get() {
        let counts = state.frame_counts();
        log::info!(
            "the last frame: {} draw calls, {} triangles",
            counts.draw_calls,
            counts.triangles
        );
    }
    end.ask();
}
