//! How long a frame takes while the car drives: for somebody who wants the number.
//!
//! With `COPPER_PACE=1` the driver that follows the right lane drives the proof run with
//! the clock of the machine, and no picture is written. The program ends when the car has
//! stopped after 420 m, and logs the times between its frames: the middle one, the one
//! that 99 of 100 frames are under, the longest, and how many took longer than a frame of
//! a 60 Hz display. With `COPPER_FILM_SEAT=1` the camera is in the driver's seat. It logs
//! the steps and the passes of the three longest frames too, as the renderer measured them.
//! `COPPER_PACE_FILE=<file>` keeps every frame, with the station of the car.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::collections::HashMap;
use std::time::Instant;

use vibe_engine::core::EndRequest;
use vibe_engine::ecs::{OptionalRes, OptionalResMut, Res, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::render::RenderState;
use vibe_engine::renderer::timing::FrameTimes;

use crate::chase::Chase;
use crate::game::{Driven, Keys};
use crate::road;
use crate::route::Route;

/// A frame of a 60 Hz display and a tenth more, in milliseconds.
const LATE: f32 = 1000.0 / 60.0 * 1.1;
/// The frames without work on models and pictures before the drive begins.
const READY: u32 = 30;
/// What the frame did up to each mark after the system of this file, which runs in the
/// logic of the game: the last part ends at that system in the next frame.
const PARTS: [&str; 5] = [
    "the rest of the logic",
    "derived values",
    "the copy for the renderer",
    "the picture and the wait for the screen",
    "input, the fixed steps and the logic before this",
];
/// A step or a pass is named in the log from this time on, in milliseconds.
const NAMED: f32 = 0.5;

/// The times that are being taken.
#[derive(Debug, Clone, Default)]
pub struct Pace {
    /// When the last frame was, and the milliseconds between the frames so far.
    last: Option<Instant>,
    frames: Vec<f32>,
    /// The frames in which everything was read.
    ready: u32,
    /// The number that the renderer gives each of those frames, and where the car was.
    numbers: Vec<(u64, f64)>,
    /// The number of the frame that is being drawn, and what the renderer measured of the
    /// frames, by their numbers.
    drawing: u64,
    measured: HashMap<u64, FrameTimes>,
    /// The milliseconds from the last frame to the phases after it, see [`PARTS`], and
    /// those of each frame.
    marks: [f32; 4],
    parts: Vec<[f32; 4]>,
}
resource!(Pace);

impl Pace {
    /// Has the renderer measure its frames, and keeps what it has measured so far.
    fn keep_the_measure(&mut self, state: &mut RenderState) {
        if !state.is_measuring() {
            state.set_measuring(true);
        }
        self.drawing = state.frame_index();
        if let Some(times) = state.frame_times() {
            self.measured
                .entry(times.frame)
                .or_insert_with(|| times.clone());
        }
    }

    /// Logs the three longest frames that the renderer measured, and a middle one.
    fn name_the_longest(&self) {
        let mut order: Vec<usize> = (0..self.frames.len())
            .filter(|at| self.measured.contains_key(&self.numbers[*at].0))
            .collect();
        order.sort_by(|a, b| self.frames[*b].total_cmp(&self.frames[*a]));
        let middle = order.get(order.len() / 2).copied();
        for at in order.iter().copied().take(3).chain(middle) {
            let (number, station) = self.numbers[at];
            let times = &self.measured[&number];
            log::info!(
                "a frame of {:.1} ms at station {station:.0}: {} {}",
                self.frames[at],
                parts(self.frames[at], self.parts[at]),
                named(times)
            );
        }
    }
}

impl Pace {
    /// Writes the station and the milliseconds of every frame into `COPPER_PACE_FILE`.
    fn keep_every_frame(&self) {
        let Some(file) = std::env::var_os("COPPER_PACE_FILE") else {
            return;
        };
        let mut text = String::from("station,ms\n");
        for ((_, station), ms) in self.numbers.iter().zip(&self.frames) {
            text += &format!("{station:.2},{ms:.3}\n");
        }
        if let Err(error) = std::fs::write(&file, text) {
            log::error!("the times of the frames are not kept: {error}");
        }
    }
}

/// The time of each of the [`PARTS`] of a frame of `whole` ms with these marks.
fn parts(whole: f32, marks: [f32; 4]) -> String {
    let ends = [marks[0], marks[1], marks[2], marks[3], whole];
    let mut text = String::new();
    let mut began = 0.0;
    for (name, end) in PARTS.iter().zip(ends) {
        text += &format!("{name} {:.1}, ", end - began);
        began = end;
    }
    text + "of it by the renderer:"
}

/// The sums of a measured frame, and its steps and passes from [`NAMED`] on.
fn named(times: &FrameTimes) -> String {
    let ms = |time: std::time::Duration| time.as_secs_f32() * 1000.0;
    let steps: f32 = times.steps.iter().map(|step| ms(step.cpu)).sum();
    let cpu: f32 = times.passes.iter().map(|pass| ms(pass.cpu)).sum();
    let gpu: f32 = times
        .passes
        .iter()
        .filter_map(|pass| pass.gpu)
        .map(ms)
        .sum();
    let mut text = format!("steps {steps:.1}, passes on the CPU {cpu:.1}, on the GPU {gpu:.1} ms;");
    for step in times.steps.iter().filter(|step| ms(step.cpu) >= NAMED) {
        text += &format!(" {} {:.1};", step.name, ms(step.cpu));
    }
    for pass in &times.passes {
        let gpu = pass.gpu.map_or(0.0, ms);
        if ms(pass.cpu) >= NAMED || gpu >= NAMED {
            text += &format!(" {} {:.1}/{gpu:.1};", pass.name, ms(pass.cpu));
        }
    }
    text
}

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
    chase.choose(crate::film::asked_view());
    app.add_system(time);
    app.add_system_in(Phase::Derive, |pace: ResMut<Pace>| mark(pace, 0));
    app.add_system_in(Phase::Collect, |pace: ResMut<Pace>| mark(pace, 1));
    app.add_system_in(Phase::Draw, |pace: ResMut<Pace>| mark(pace, 2));
    app.add_system_in(Phase::Input, |pace: ResMut<Pace>| mark(pace, 3));
}

/// Notes when a phase of the frame was reached.
fn mark(mut pace: ResMut<Pace>, which: usize) {
    if let Some(last) = pace.last {
        pace.marks[which] = last.elapsed().as_secs_f32() * 1000.0;
    }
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
    (driven, route): (Res<Driven>, OptionalRes<Route>),
    seen: (OptionalRes<AssetQueue>, OptionalResMut<RenderState>),
) {
    let mut seen = seen;
    let idle = seen.0.get().is_none_or(AssetQueue::is_idle);
    pace.ready = if idle { (pace.ready + 1).min(READY) } else { 0 };
    if pace.ready < READY || driven.loads[0] <= 0.0 {
        return;
    }
    keys.autopilot = true;
    let now = Instant::now();
    if let Some(last) = pace.last.replace(now) {
        pace.frames.push((now - last).as_secs_f32() * 1000.0);
        let drawn = (pace.drawing, driven.station);
        pace.numbers.push(drawn);
        let marks = pace.marks;
        pace.parts.push(marks);
    }
    if let Some(state) = seen.1.get_mut() {
        pace.keep_the_measure(state);
    }
    // After the first drive, or near the end of a route.
    let last = route.get().map_or(road::FIRST_DRIVE, |on| on.end - 30.0);
    let has_stopped = driven.station > last && driven.speed.abs() < 0.05;
    if !has_stopped || pace.frames.is_empty() {
        return;
    }
    let mut sorted = pace.frames.clone();
    sorted.sort_by(f32::total_cmp);
    let late = sorted.iter().filter(|frame| **frame > LATE).count();
    log::info!(
        "{} frames of the drive in {:.1} s: the middle one {:.1} ms, 99 of 100 under {:.1} ms, the longest {:.1} ms, {late} longer than {LATE:.1} ms",
        sorted.len(),
        sorted.iter().sum::<f32>() / 1000.0,
        at(&sorted, 0.5),
        at(&sorted, 0.99),
        at(&sorted, 1.0),
    );
    pace.keep_every_frame();
    if let Some(state) = seen.1.get() {
        let counts = state.frame_counts();
        log::info!(
            "the last frame: {} draw calls, {} triangles",
            counts.draw_calls,
            counts.triangles
        );
    }
    pace.name_the_longest();
    end.ask();
}
