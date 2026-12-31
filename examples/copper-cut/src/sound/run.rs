//! The sound of the proof run, without a sound device: to listen to it from a file, and to
//! test what is heard on the road itself.

use std::path::Path;
use std::sync::atomic::Ordering;

use vibe_engine::physics::VehicleState;

use super::{car_slide, car_wet_load, wheels_on, Beside, Heard, Mixer, Said};
use crate::autopilot::{pace_to, LANE};
use crate::car::WHEELBASE;
use crate::collision;
use crate::driving::Controls;
use crate::game::{engine_now, Car};
use crate::road;
use crate::route::Route;
use crate::sim::Sim;

/// The samples in a second.
pub const RATE: u32 = 48_000;
/// The steps of the drive in a second, and the most of them: a minute and a half.
const STEPS: u32 = 60;
const MOST: u32 = 90 * STEPS;
/// The seconds in which the car stands before the drive and after it.
const STANDS: u32 = 2;

/// What is heard on the proof run, and where the car was.
#[derive(Debug, Clone, Default)]
pub struct Run {
    /// The frames, left and right.
    pub frames: Vec<[f32; 2]>,
    /// The station of the survey after each step.
    pub stations: Vec<f64>,
    /// The seconds at which the front and the rear axle went over the iron. Their hits come
    /// [`HIT_DELAY`](super::HIT_DELAY) later.
    pub iron: [f64; 2],
    /// The seconds at which each axle came into a pool.
    pub pools: [Vec<f64>; 2],
    /// How much the tyres slid in each step, from 0 to 1, on the route of a pack.
    pub slides: Vec<f32>,
}

impl Run {
    /// The frames of one step.
    #[must_use]
    pub fn of_step(&self, step: usize) -> &[[f32; 2]] {
        let long = (RATE / STEPS) as usize;
        self.frames
            .get(step * long..(step + 1) * long)
            .unwrap_or(&[])
    }
}

/// Drives the proof run and makes its sound, from the seat or from behind the car.
///
/// # Panics
///
/// When the road of the first drive cannot be read.
#[must_use]
pub fn proof_run(inside: bool) -> Run {
    run_along(LANE, inside)
}

/// The middle of a car whose right wheels go through the pools of the gutter, in metres to
/// the right of the middle of the road.
pub const GUTTER: f64 = 2.3;

/// The proof run on the line that is `right` metres to the right of the middle of the road.
///
/// # Panics
///
/// When the road of the first drive cannot be read.
#[must_use]
pub fn run_along(right: f64, inside: bool) -> Run {
    let mut sim = Sim::on_road_at(road::START, right);
    let mut heard = Heard::default();
    let mut mixer = Mixer::new(&heard.now, RATE);
    let mut run = Run::default();
    let (mut has_arrived, mut stood) = (false, 0);
    for step in 0..MOST {
        // The driver of the proof run goes on up the hill at a crawl. This one has arrived.
        has_arrived |= sim.surveyed() > road::FIRST_DRIVE && sim.speed() < 0.5;
        let controls = if step < STANDS * STEPS || has_arrived {
            sim.step(Controls::default());
            Controls::default()
        } else {
            sim.step_with_autopilot()
        };
        heard.tell(&said(&sim, controls, inside));
        run.frames
            .extend((0..RATE / STEPS).map(|_| mixer.frame(&heard.now)));
        run.stations.push(sim.surveyed());
        for (seen, told) in run.pools.iter_mut().zip(&heard.now.pools) {
            let at = told.load(Ordering::Relaxed) as f64 / 1.0e6;
            if at > 0.0 && seen.last() != Some(&at) {
                seen.push(at);
            }
        }
        stood += u32::from(has_arrived);
        if stood > STANDS * STEPS {
            break;
        }
    }
    let iron = heard.now.hits.each_ref();
    run.iron = iron.map(|hit| hit.load(Ordering::Relaxed) as f64 / 1.0e6);
    run
}

/// The steps in which the car settles on its wheels before the drive of a route begins, and the
/// most steps of that drive: five minutes. Both are those of the films of a route.
const SETTLES: u32 = 120;
const MOST_ON_A_ROUTE: u32 = 18_000;

/// Drives the route of a pack to its end as the films of it do, and makes its sound, from the
/// seat or from behind the car. The first frame of the sound is that of the first step.
///
/// # Errors
///
/// When the solid things of the pack cannot be read, or when the car does not come to the end.
pub fn run_on(route: &Route, pack: &Path, inside: bool) -> Result<Run, String> {
    let solids = collision::read(&collision::folder_of(pack))?;
    let mut sim = Sim::on_solids(&solids, route.start);
    sim.course = Some(route.course.clone());
    sim.line = (route.lane, Some(0.0));
    let mut heard = Heard {
        beside: Beside::of_pack(pack),
        ..Default::default()
    };
    let mut mixer = Mixer::new(&heard.now, RATE).over(heard.beside.bed());
    let mut run = Run::default();
    for step in 0..SETTLES + MOST_ON_A_ROUTE {
        let settles = step < SETTLES;
        if !settles {
            sim.line.1 = Some(pace_to(route.end, sim.surveyed()));
        }
        let controls = sim.step_with_autopilot();
        heard.tell(&said(&sim, controls, inside));
        let frames = (0..RATE / STEPS).map(|_| mixer.frame(&heard.now));
        if settles {
            // The idle and the levels settle too, unheard.
            frames.for_each(drop);
            continue;
        }
        run.frames.extend(frames);
        run.stations.push(sim.surveyed());
        run.slides.push(heard.now.slide.get());
        if sim.surveyed() > route.end - 30.0 && sim.speed().abs() < 0.05 {
            return Ok(run);
        }
    }
    let last = run.stations.last().copied().unwrap_or_default();
    Err(format!(
        "the car did not come to the end, only to {last:.0} m"
    ))
}

/// What the game would tell the sound of this step.
fn said(sim: &Sim, controls: Controls, inside: bool) -> Said {
    let course = sim.course.as_ref().expect("the car is on the road");
    let (place, right) = sim.place.unwrap_or_default();
    let half = f64::from(WHEELBASE) / 2.0;
    let car = Car {
        controls,
        driver: sim.driver.clone(),
        ..Default::default()
    };
    let state = sim.app.world().get::<VehicleState>(sim.car);
    Said {
        step: 1.0 / f64::from(STEPS),
        engine: engine_now(&car),
        speed: sim.speed(),
        station: course.surveyed(place),
        axles: [place + half, place - half].map(|axle| course.surveyed(axle)),
        right,
        half: course.road.width_at(place) / 2.0,
        wet_load: state.map_or(0.0, car_wet_load),
        slide: state.map_or(0.0, car_slide),
        ear: sim.transform(),
        wheels: state.map_or([None; 4], |state| wheels_on(course, state, place)),
        inside,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loudness of some frames, in decibels under the most that there is.
    fn level(frames: &[[f32; 2]]) -> f32 {
        let sum: f32 = frames.iter().flatten().map(|side| side * side).sum();
        10.0 * (sum / (2 * frames.len()).max(1) as f32).max(1e-12).log10()
    }

    #[test]
    fn the_proof_run_begins_and_ends_with_the_idle_and_stays_under_the_limit() {
        for inside in [false, true] {
            let run = proof_run(inside);
            let steps = run.stations.len();
            assert!(run.stations[steps - 1] > road::FIRST_DRIVE);
            let most = run.frames.iter().flatten();
            let most = most.fold(0.0_f32, |most, side| most.max(side.abs()));
            // The sheet leaves 3 dB.
            assert!((0.2..0.71).contains(&most), "{most}");
            let seconds =
                |from: usize, to: usize| &run.frames[from * RATE as usize..to * RATE as usize];
            let idle = level(seconds(1, 2));
            let pull = level(seconds(3, 5));
            let whole = run.frames.len() / RATE as usize;
            let end = level(seconds(whole - 1, whole));
            assert!(pull > idle + 6.0, "idle {idle}, pull {pull}");
            assert!((end - idle).abs() < 2.0, "idle {idle}, end {end}");
        }
    }
    #[test]
    fn both_hits_of_the_iron_stand_out_of_the_engine() {
        for inside in [false, true] {
            let run = proof_run(inside);
            // The car goes at about 12 m/s there, and its axles are 2.7 m apart.
            let apart = run.iron[1] - run.iron[0];
            assert!((0.2..0.25).contains(&apart), "{apart} s");
            for axle in run.iron {
                let from = |seconds: f64| ((axle + seconds) * f64::from(RATE)) as usize;
                let before = level(&run.frames[from(-0.04)..from(0.02)]);
                // The loudest 20 ms around the moment of the hit.
                let hit = (0..8).map(|part| from(0.02 + f64::from(part) * 0.01));
                let hit = hit.map(|start| level(&run.frames[start..start + 960]));
                let hit = hit.fold(f32::MIN, f32::max);
                assert!(hit > before + 5.0, "before {before}, hit {hit}, {inside}");
            }
        }
    }
    #[test]
    fn the_pools_slap_in_the_gutter_and_not_on_the_line_of_the_proof_run() {
        assert!(proof_run(false).pools.iter().all(Vec::is_empty));
        let run = run_along(GUTTER, false);
        let [front, rear] = &run.pools;
        // An axle splashes again after 0.12 s without water, so that pools close to each
        // other are one splash at this speed.
        for axle in [front, rear] {
            assert!((6..=15).contains(&axle.len()), "{axle:?}");
            assert!(
                axle.windows(2).all(|two| two[1] - two[0] > 0.12),
                "{axle:?}"
            );
        }
        // The first pool of both: the rear axle comes 2.7 m later.
        assert!((0.1..0.6).contains(&(rear[0] - front[0])));
        let dry = run_along(LANE, false);
        let slap = |run: &Run, at: f64| {
            let from = ((at + 0.045) * f64::from(RATE)) as usize;
            let part = &run.frames[from..from + 2400];
            // What the engine has little of.
            let high = part.windows(2).map(|two| [two[1][1] - two[0][1]; 2]);
            level(&high.collect::<Vec<_>>())
        };
        let heard = front
            .iter()
            .filter(|at| slap(&run, **at) > slap(&dry, **at) + 3.0);
        let heard = heard.count();
        println!("{heard} of {} slaps stand out", front.len());
        assert!(heard * 3 >= front.len() * 2, "{heard} of {}", front.len());
    }
}
