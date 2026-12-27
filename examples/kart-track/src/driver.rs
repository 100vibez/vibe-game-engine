//! What is kept from step to step between the keys and the wheels: the steering as it
//! runs to where a key holds it, and the drift.

use vibe_engine::physics::{VehicleDrive, VehicleState};

use crate::driving::{ask, grip_in_drift, Controls, Turning, KEY_TIME};
use crate::track::surface;

/// The speed under which there is no drift, in m/s.
const DRIFT_SPEED: f32 = 8.0;
/// How far the steering has to be turned for a drift to begin.
const DRIFT_STEER: f32 = 0.25;
/// The steering against the bend that ends a drift.
const DRIFT_REVERSED: f32 = 0.5;
/// The tightest circle of a drift, in metres.
const DRIFT_RADIUS: f32 = 6.0;
/// The most pull to the side that a drift asks for, in m/s².
const DRIFT_PULL: f32 = 18.5;
/// The seconds in which a drift comes in, and in which it goes out.
const DRIFT_TIMES: (f32, f32) = (0.12, 0.24);
/// How far the tail is shown to step out in a drift, in radians: 12 degrees at a quarter
/// of the steering and 24 degrees at all of it.
const DRIFT_SLIP: (f32, f32) = (0.209_439_5, 0.418_879);

/// The tightest bend of a drift at a speed, in 1/m: what full steering into it gives.
#[must_use]
pub fn tightest(speed: f32) -> f32 {
    (1.0 / DRIFT_RADIUS).min(DRIFT_PULL / (speed * speed).max(1.0e-6))
}

/// The most pull to the side of a drift, as a part of the weight of the kart.
pub const DRIFT_HOLD: f32 = DRIFT_PULL / 9.81;

/// What the kart is seen to do, for the rules of the driver.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen<'a> {
    /// Its speed along its nose, in m/s.
    pub speed: f32,
    /// What its wheels did in the last step.
    pub state: Option<&'a VehicleState>,
}

impl Seen<'_> {
    /// Whether the kart stands on the deck: two wheels or more on ground, and none of
    /// them beside the deck. A wheel that a bend lifts for a moment ends nothing.
    fn is_on_deck(&self) -> bool {
        let wheels = self.state.map_or(&[][..], |state| &state.wheels);
        let grounded = wheels.iter().filter(|wheel| wheel.is_grounded());
        let beside = |wheel: &&vibe_engine::physics::WheelState| wheel.surface.0 == surface::RUNOFF;
        grounded.clone().count() >= 2 && !grounded.clone().any(|wheel| beside(&wheel))
    }
}

/// The driver's side of one kart.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Driver {
    /// Where the steering is, from -1 at full right to 1 at full left.
    pub steer: f32,
    /// The side of the bend of a drift: 1 to the left, -1 to the right, 0 for none.
    pub drift: f32,
    /// How far the drift has come in, from 0 to 1.
    pub drift_part: f32,
    /// How far the body is shown with its nose turned into the bend, in radians: positive
    /// to the left. The body that drives keeps its nose along its way; the tail that
    /// steps out is for the eye.
    pub shown_slip: f32,
    /// How the wheels were set by the drift when it was last held.
    drift_turning: Turning,
    /// Whether the drift button was held in the step before.
    held: bool,
}

impl Driver {
    /// One step: from what the driver does and what the kart is seen to do, to what is
    /// asked of the wheels. `step` is the length of the step in seconds.
    ///
    /// `controls.steer` is where the driver wants the steering. With `keys` it runs there
    /// in a fifth of a second for the whole way, as a key has no half; a stick is taken
    /// as it is.
    pub fn step(&mut self, controls: Controls, keys: bool, seen: Seen, step: f32) -> VehicleDrive {
        let wanted = controls.steer.clamp(-1.0, 1.0);
        let most = if keys { step / KEY_TIME } else { 2.0 };
        self.steer += (wanted - self.steer).clamp(-most, most);
        self.drift(controls, seen);
        let (time_in, time_out) = DRIFT_TIMES;
        if self.drift == 0.0 {
            self.drift_part = (self.drift_part - step / time_out).max(0.0);
        } else {
            self.drift_part = (self.drift_part + step / time_in).min(1.0);
            self.drift_turning = self.turning_in_drift(seen.speed);
        }
        self.show_slip(step);
        let steered = Turning::steered(self.steer, seen.speed);
        let turning = steered.towards(self.drift_turning, self.drift_part);
        let steered = Controls {
            steer: self.steer,
            ..controls
        };
        let grip = grip_in_drift(self.drift_part);
        ask(steered, turning, grip, seen.speed, seen.state, step)
    }

    /// Begins, holds or ends the drift.
    fn drift(&mut self, controls: Controls, seen: Seen) {
        let pressed = controls.drift && !self.held;
        self.held = controls.drift;
        let can_drift = seen.speed > DRIFT_SPEED && seen.is_on_deck() && controls.brake <= 0.0;
        if self.drift == 0.0 {
            if pressed && can_drift && self.steer.abs() > DRIFT_STEER {
                self.drift = 1.0_f32.copysign(self.steer);
            }
            return;
        }
        let is_reversed = self.steer * self.drift < -DRIFT_REVERSED;
        if !controls.drift || !can_drift || is_reversed {
            self.drift = 0.0;
        }
    }

    /// How far the driver steers into the bend of the drift, from 0 to 1.
    fn steered_in(&self) -> f32 {
        (self.steer * self.drift).clamp(0.0, 1.0)
    }

    /// How the wheels are set in a drift: the steering into the bend sets how tight the
    /// kart goes around, no tighter than a circle of 6 m and no harder than 18.5 m/s².
    /// Without steering it goes straight.
    fn turning_in_drift(&self, speed: f32) -> Turning {
        Turning::around(self.steered_in() * tightest(speed) * self.drift)
    }

    /// Moves the nose that is shown towards where the drift has it: there in 0.12 s for
    /// the whole way, and back in 0.24 s.
    fn show_slip(&mut self, step: f32) {
        let (quarter, full) = DRIFT_SLIP;
        let into = self.steered_in();
        let wanted = if into < 0.25 {
            quarter * (into / 0.25)
        } else {
            quarter + (full - quarter) * ((into - 0.25) / 0.75)
        };
        let (time_in, time_out) = DRIFT_TIMES;
        let time = if self.drift == 0.0 { time_out } else { time_in };
        let most = full * step / time;
        let off = wanted * self.drift - self.shown_slip;
        self.shown_slip += off.clamp(-most, most);
    }
}
