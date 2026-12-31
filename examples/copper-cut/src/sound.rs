//! The sound of the drive. No file is played: the game makes every sample.
//!
//! The four parts, in the order in which the driver misses them: the engine at the turns of
//! the dial, the iron grate at station 118 with one hit for each axle, the engine as the
//! slate at the left gives it back, and the tyres on the wet road.
//!
//! The grate, the slate and the pools stand on the first road. The route of a pack has none
//! of them, so there the car is heard without them: see [`Beside`].

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

mod iron;
mod mixer;
mod motor;
mod parts;
pub mod pools;
pub mod run;
mod splash;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use vibe_engine::assets::{AssetNames, Assets};
use vibe_engine::audio::{AudioSource, Sound};
use vibe_engine::core::{FixedTime, PhysicsSystems};
use vibe_engine::ecs::{Commands, Query, Res, ResMut, SystemOrder};
use vibe_engine::physics::VehicleState;
use vibe_engine::prelude::*;

use crate::car::MASS;
use crate::chase::Chase;
use crate::game::{Car, Driven, EngineNow};
use crate::road::{surface, Course};
use crate::route::Route;

pub use mixer::{Mixer, Now, HIT_DELAY, IDLE};

/// The station of the iron grate, in metres.
pub const GRATE: f64 = 118.0;
/// How much of the engine the slate gives back, at the stations of the road: all of it
/// along the two cuts, nothing where the slate is low or ends.
const SLATE: [(f64, f32); 8] = [
    (0.0, 1.0),
    (118.0, 1.0),
    (125.0, 0.0),
    (165.0, 0.0),
    (180.0, 1.0),
    (290.0, 1.0),
    (312.0, 0.0),
    (420.0, 0.0),
];
/// The foot of the slate is this far from the edge of the road, in metres: the gravel and
/// the ditch.
const BESIDE: f64 = 0.9;
/// One metre up, where the sound comes back from, the face leans back by this.
const LEANS: f64 = 0.28;
/// From here on the foot of the slate goes away from the road, to the yard of the house: the
/// stations, and how far it is from the middle of the road.
const GOES_BACK: f64 = 290.0;
const FOOT: [(f64, f64); 3] = [(310.0, 6.6), (320.0, 9.5), (326.0, 12.0)];
/// The speed of sound, in m/s.
const SOUND: f64 = 343.0;

/// How much of the engine the slate gives back at a station.
#[must_use]
pub fn slate_at(station: f64) -> f32 {
    let after = SLATE.iter().position(|key| key.0 >= station);
    let Some(after) = after else {
        return 0.0;
    };
    let (from, to) = (SLATE[after.max(1) - 1], SLATE[after.max(1)]);
    let part = ((station - from.0) / (to.0 - from.0)).clamp(0.0, 1.0) as f32;
    // A smooth way from key to key, without a corner that is heard.
    let part = part * part * (3.0 - 2.0 * part);
    from.1 + (to.1 - from.1) * part
}

/// How far the foot of the slate is from the middle of the road at a station, in metres.
/// `half` is half the width of the road.
#[must_use]
pub fn slate_foot(station: f64, half: f64) -> f64 {
    let mut from = (GOES_BACK, half + BESIDE);
    for to in FOOT {
        if station < to.0 {
            let part = ((station - from.0) / (to.0 - from.0)).max(0.0);
            return from.1 + (to.1 - from.1) * part;
        }
        from = to;
    }
    from.1
}

/// The seconds that the sound of the car needs to the slate and back, when its foot is
/// `foot` metres to the left of the middle of the road and the car `right` metres to the
/// right of it.
#[must_use]
pub fn slate_delay(foot: f64, right: f64) -> f32 {
    ((2.0 * (foot + LEANS + right) / SOUND) as f32).clamp(0.012, 0.085)
}

/// When an axle went over the grate in a step, as a part of the step from 0 to 1. The step
/// took it from the station `from` to the station `to`, forwards or backwards.
#[must_use]
pub fn crossing(from: f64, to: f64) -> Option<f64> {
    let (before, after) = (from - GRATE, to - GRATE);
    let is_over = (before < 0.0 && after >= 0.0) || (before > 0.0 && after <= 0.0);
    is_over.then(|| before / (before - after))
}

/// What stands on a road and beside it that is heard as the car goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Beside {
    /// The iron grate, the slate and the pools of the first road, at its stations.
    #[default]
    FirstRoad,
    /// Nothing. The stations of a route are its own, and none of the three is there.
    Nothing,
}

impl Beside {
    /// What stands beside the road of a game: that of the first drive, or a route.
    #[must_use]
    pub fn of(route: Option<&Route>) -> Self {
        route.map_or(Self::FirstRoad, |_| Self::Nothing)
    }
}

/// What the sound of the car is told, and what is kept from step to step.
#[derive(Debug, Default)]
pub struct Heard {
    /// What stands beside the road.
    beside: Beside,
    /// What the car does now.
    now: Arc<Now>,
    /// The seconds of the steps so far.
    seconds: f64,
    /// The stations of the front and the rear axle after the last step.
    axles: Option<[f64; 2]>,
    /// The stations of the wheels after the last step, of those that stood on the road.
    wheels: [Option<f64>; 4],
    /// The seconds at which each axle was last in water.
    wet: [f64; 2],
}
resource!(Heard);

/// Adds the sound of the car. It needs the car and the road of the game.
pub struct CarSoundPlugin;

impl Plugin for CarSoundPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Heard::default());
        app.add_startup_system(start);
        app.add_system_in(Phase::FixedStep, follow.after(PhysicsSystems::Dim3));
    }
}

/// The name of the sound. No file has it.
const NAME: &str = "made/car";

/// Makes the sound and plays it. It is not placed in the world: the ear is always at the
/// car, and the sound itself says what is left and right.
fn start(
    route: Option<Res<Route>>,
    mut heard: ResMut<Heard>,
    mut names: ResMut<AssetNames>,
    mut holds: ResMut<AssetHolds>,
    mut sounds: ResMut<Assets<Sound>>,
    mut commands: Commands,
) {
    heard.beside = Beside::of(route.as_deref());
    let handle = holds.hold::<Sound>(&mut names, NAME);
    sounds.insert_with_id(handle.id(), car(heard.now.clone()));
    commands.spawn((
        Name::new("Sound of the car"),
        AudioSource::new(NAME).not_spatial().with_priority(100),
    ));
}

/// Tells the sound what the car does, after each step.
fn follow(
    (time, course, chase): (Res<FixedTime>, Res<Course>, Res<Chase>),
    (engine, driven): (Res<EngineNow>, Res<Driven>),
    cars: Query<&VehicleState, With<Car>>,
    mut heard: ResMut<Heard>,
) {
    heard.tell(&Said {
        step: time.step().as_secs_f64(),
        engine: *engine,
        speed: driven.speed,
        station: driven.station,
        axles: driven.axles,
        right: driven.right,
        half: course.road.width_at(course.at(driven.station)) / 2.0,
        wet_load: cars.iter().next().map_or(0.0, car_wet_load),
        wheels: cars.iter().next().map_or([None; 4], |state| {
            wheels_on(&course, state, course.at(driven.station))
        }),
        inside: chase.from_the_seat(),
    });
}

/// What the sound is told of one step.
#[derive(Debug, Clone, Copy)]
struct Said {
    /// The seconds of the step.
    step: f64,
    engine: EngineNow,
    /// The speed along the nose, in m/s.
    speed: f32,
    /// The stations of the car, and of its front and its rear axle.
    station: f64,
    axles: [f64; 2],
    /// How far the car is to the right of the middle of the road, and half its width.
    right: f64,
    half: f64,
    /// How much of its weight the car puts on the wet road.
    wet_load: f32,
    /// Its wheels, of those that stand on the road.
    wheels: [Option<Rolls>; 4],
    /// The ear is in the car.
    inside: bool,
}

/// Where a wheel stands on the road.
#[derive(Debug, Clone, Copy)]
struct Rolls {
    /// The station of the survey, and how far it is from the right edge of the road.
    station: f64,
    inward: f64,
    /// The load on it, 1 when the car stands.
    load: f32,
}

impl Heard {
    /// Writes what the car did in a step for the thread of the sound.
    fn tell(&mut self, said: &Said) {
        let began = self.seconds;
        self.seconds += said.step;
        let now = &self.now;
        now.rpm.set(said.engine.rpm);
        now.torque.set(said.engine.torque);
        now.cut.store(said.engine.is_shifting, Ordering::Relaxed);
        now.inside.store(said.inside, Ordering::Relaxed);
        now.speed.set(said.speed);
        now.wet_load.set(said.wet_load);
        let is_first_road = self.beside == Beside::FirstRoad;
        let slate = if is_first_road {
            slate_at(said.station)
        } else {
            0.0
        };
        now.rock.set(slate);
        let foot = slate_foot(said.station, said.half);
        now.rock_delay.set(slate_delay(foot, said.right));
        let Some(last) = self.axles.replace(said.axles) else {
            return;
        };
        // A car that is put back does not drive over what is between.
        if (said.axles[0] - last[0]).abs() > MOST_IN_A_STEP {
            now.resets.fetch_add(1, Ordering::Relaxed);
            self.wheels = [None; 4];
            return;
        }
        if !is_first_road {
            return;
        }
        for axle in 0..2 {
            if let Some(part) = crossing(last[axle], said.axles[axle]) {
                strike(now, axle, began + part * said.step);
            }
        }
        self.splash(said, began);
    }

    /// Tells of each axle that came into a pool in this step. Two wheels of an axle are one
    /// slap, and the next one needs a moment without water.
    fn splash(&mut self, said: &Said, began: f64) {
        for (wheel, rolls) in said.wheels.iter().enumerate() {
            let last = std::mem::replace(&mut self.wheels[wheel], rolls.map(|on| on.station));
            let (Some(last), Some(on)) = (last, rolls) else {
                continue;
            };
            let Some(part) = pools::wet_from(last, on.station, on.inward) else {
                continue;
            };
            let (axle, at) = (wheel / 2, began + part * said.step);
            let is_new = at - std::mem::replace(&mut self.wet[axle], at) > CLEAR;
            // A wheel that creeps into the water makes no slap.
            let strength = (said.speed.abs() / 16.0).powi(2).min(1.6) * on.load.min(1.5);
            if is_new && strength > 0.01 {
                self.now.slaps[axle].set(strength);
                tell(&self.now.pools[axle], at);
            }
        }
    }
}

/// The seconds without water after which an axle can splash again.
const CLEAR: f64 = 0.12;

/// Where the wheels of the car stand, near the station `near` of the road.
fn wheels_on(course: &Course, state: &VehicleState, near: f64) -> [Option<Rolls>; 4] {
    let mut rolls = [None; 4];
    for (rolls, wheel) in rolls.iter_mut().zip(&state.wheels) {
        if wheel.ground.is_none() || wheel.load <= 0.0 {
            continue;
        }
        let place = (course.road).place_of(wheel.point.as_dvec3(), Some((near, 20.0)));
        *rolls = Some(Rolls {
            station: course.surveyed(place.station),
            inward: course.road.width_at(place.station) / 2.0 - place.right,
            load: wheel.load / (MASS * EARTH / 4.0),
        });
    }
    rolls
}

/// A car that is this far from where it was a step ago was put there, in metres.
const MOST_IN_A_STEP: f64 = 3.0;
/// The pull of the earth, in m/s².
const EARTH: f32 = 9.81;

/// How much of its weight the car puts on the wet pavement: 1 when it stands there.
fn car_wet_load(state: &VehicleState) -> f32 {
    let on_the_road = (state.wheels.iter())
        .filter(|wheel| wheel.ground.is_some() && wheel.surface.0 == surface::ASPHALT);
    on_the_road.map(|wheel| wheel.load).sum::<f32>() / (MASS * EARTH)
}

/// The sound of the car for an output, which follows `now`.
#[must_use]
pub fn car(now: Arc<Now>) -> Sound {
    Sound::made_by(move |rate| {
        let now = now.clone();
        let mut mixer = Mixer::new(&now, rate);
        move || Some(mixer.frame(&now))
    })
}

/// Writes the moment of a hit, in seconds of the game, for the front (0) or the rear axle.
pub fn strike(now: &Now, axle: usize, seconds: f64) {
    tell(&now.hits[axle], seconds);
}

/// Writes a moment, in seconds of the game.
fn tell(moment: &AtomicU64, seconds: f64) {
    // 0 is "none yet", so that the first microsecond counts as the second.
    let at = ((seconds * 1.0e6) as u64).max(1);
    moment.store(at, Ordering::Relaxed);
}

#[cfg(test)]
mod tests;
