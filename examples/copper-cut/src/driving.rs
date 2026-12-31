//! From what the driver does to what is asked of the four wheels: the rule of the car, as
//! its build sheet and the amendment of its controller give it.

use kart_track::exact::{angle, tangent};
use vibe_engine::physics::{VehicleDrive, VehicleState, WheelDrive};

use crate::car::{GRIP, MASS, TRACKS, WHEELBASE};
use crate::gearbox::Gearbox;

/// The speed that the car does not pass, in m/s: 310 km/h.
pub const TOP_SPEED: f32 = 86.0;
/// What the engine gives at full throttle on level road, in m/s² at a speed in m/s.
const SPEED_UP: [(f32, f32); 5] = [
    (0.0, 8.5),
    (28.0, 7.5),
    (50.0, 4.0),
    (70.0, 1.6),
    (86.0, 0.0),
];
/// No more than this is asked for, in m/s²: a dry launch takes about 4 s to 100 km/h.
const MOST_SPEED_UP: f32 = 7.2;
/// How much of the drive full steering takes away: at full lock a quarter is left.
const LESS_WHEN_STEERED: f32 = 0.75;
/// What the brake asks for, in m/s², and the part of it at the front wheels.
pub const SLOW_DOWN: (f32, f32) = (10.5, 0.62);
/// What slows the car with both pedals released, in m/s²: this, and this times the square
/// of the speed.
const COAST: (f32, f32) = (0.55, 0.000_45);
/// Backwards: how fast the car goes at most, in m/s, and how it speeds up, in m/s².
const REVERSE: (f32, f32) = (6.0, 3.0);
/// What holds the car where it stands with both pedals released, in m/s²: it does not roll
/// down a hill before the driver wants to go.
const HOLD: f32 = 4.0;
/// The seconds in which the steering follows the driver.
const STEER_TIME: f32 = 0.09;
/// How far the inner front wheel turns at full steering, in degrees at a speed in m/s.
const LOCK: [(f32, f32); 5] = [
    (0.0, 32.0),
    (10.0, 20.0),
    (20.0, 10.0),
    (40.0, 6.0),
    (86.0, 3.0),
];

/// The seconds in which a key that is held turns the steering all the way, and in which the
/// steering comes back when it is let go or the other key is held.
const KEY_TIME: (f32, f32) = (0.35, 0.18);
/// The turning that a held key asks for at most, in parts of what dry tyres can hold: a
/// little over it, so that a key gives the tightest bend there is.
const KEY_REACH: f32 = 1.1;
/// The pull of the earth, in m/s².
const EARTH: f32 = 9.81;

/// What the driver does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Controls {
    /// The steering: from -1 at full right to 1 at full left.
    pub steer: f32,
    /// The throttle, from 0 to 1.
    pub throttle: f32,
    /// The brake, from 0 to 1. At a standstill it drives the car backwards.
    pub brake: f32,
}

/// A value of a table of keys at a place, straight between its keys and held at its ends.
fn keyed(table: &[(f32, f32)], at: f32) -> f32 {
    let at = at.clamp(table[0].0, table[table.len() - 1].0);
    let after = table.iter().position(|key| key.0 >= at).unwrap_or(0).max(1);
    let (from, to) = (table[after - 1], table[after]);
    from.1 + (to.1 - from.1) * ((at - from.0) / (to.0 - from.0))
}

/// How far the inner front wheel turns at full steering at a speed, in degrees.
#[must_use]
pub fn lock(speed: f32) -> f32 {
    keyed(&LOCK, speed.abs())
}

/// What the engine can give at a speed, in m/s².
#[must_use]
pub fn speed_up(speed: f32) -> f32 {
    keyed(&SPEED_UP, speed.abs()).min(MOST_SPEED_UP)
}

/// How the car goes around: the bend of the way of the middle of its rear axle, in 1/m.
/// Positive to the left. Every wheel is turned so that it rolls around the same point,
/// which is on the line of the rear axle.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Turning {
    /// The bend, in 1/m.
    pub bend: f32,
}

impl Turning {
    /// The turning that the steering asks for at a speed: at full steering the inner front
    /// wheel is at the lock of that speed.
    #[must_use]
    pub fn steered(steer: f32, speed: f32) -> Self {
        let inner = (lock(speed) * steer.abs().min(1.0)).to_radians();
        if inner < 1.0e-5 {
            return Self::default();
        }
        // The inner front wheel is on a circle of wheelbase over tangent about the point,
        // and half a track nearer to it than the middle line.
        let side = WHEELBASE / tangent(inner) + TRACKS.0 / 2.0;
        Self {
            bend: (1.0 / side).copysign(steer),
        }
    }

    /// The angle of the wheel that is `right` of the middle line and `forward` of the
    /// middle of the axles, in radians. Positive to the left.
    #[must_use]
    pub fn wheel(self, right: f32, forward: f32) -> f32 {
        angle((forward + WHEELBASE / 2.0) * self.bend / (right * self.bend + 1.0))
    }

    /// The angles of the four wheels: front left, front right, rear left, rear right.
    #[must_use]
    pub fn wheels(self) -> [f32; 4] {
        let (front, rear, axle) = (TRACKS.0 / 2.0, TRACKS.1 / 2.0, WHEELBASE / 2.0);
        [
            self.wheel(-front, axle),
            self.wheel(front, axle),
            self.wheel(-rear, -axle),
            self.wheel(rear, -axle),
        ]
    }
}

/// The steering at which the tyres hold no more at a speed, from 0 to 1: at walking pace all
/// of it, at 90 km/h about a third. More only drags the front wheels over the road.
#[must_use]
pub fn reach(speed: f32) -> f32 {
    let bend = KEY_REACH * GRIP.0 * EARTH / (speed * speed).max(1.0);
    // The angle of the inner front wheel on that bend, as `Turning::steered` has it.
    let side = 1.0 / bend - TRACKS.0 / 2.0;
    if side <= 0.0 {
        return 1.0;
    }
    (angle(WHEELBASE / side).to_degrees() / lock(speed)).min(1.0)
}

/// The steering of somebody who has only keys: a key is down or not, so the steering comes
/// in while it is held, and goes as far as the tyres can follow.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KeySteering {
    /// How far it is, in parts of its [`reach`]: from -1 at full right to 1 at full left.
    turned: f32,
}

impl KeySteering {
    /// One frame of `seconds`: `key` is 1 for left, -1 for right, and 0 for none or both.
    /// Returns the steering for [`Controls`].
    pub fn step(&mut self, key: f32, speed: f32, seconds: f32) -> f32 {
        let is_back = key == 0.0 || key * self.turned < 0.0;
        let time = if is_back { KEY_TIME.1 } else { KEY_TIME.0 };
        // On the way back it stops at the middle, and goes on from there at the other pace.
        let wanted = if is_back { 0.0 } else { key };
        let most = seconds / time;
        self.turned += (wanted - self.turned).clamp(-most, most);
        self.turned * reach(speed)
    }
}

/// The driver's side of the car: where the steering is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Driver {
    /// Where the steering is, from -1 at full right to 1 at full left.
    pub steer: f32,
    /// The gearbox, and how fast the engine turns.
    pub gearbox: Gearbox,
}

impl Driver {
    /// One step: from what the driver does and what the car is seen to do, to what is
    /// asked of the wheels. `speed` is along the nose in m/s, `step` in seconds.
    pub fn step(
        &mut self,
        controls: Controls,
        speed: f32,
        state: Option<&VehicleState>,
        step: f32,
    ) -> VehicleDrive {
        let wanted = controls.steer.clamp(-1.0, 1.0);
        self.steer += (wanted - self.steer) * (1.0 - (-step / STEER_TIME).exp());
        let steered = Controls {
            steer: self.steer,
            ..controls
        };
        let backwards = is_backwards(steered, speed);
        let drives = self.gearbox.step(speed, steered.throttle, backwards, step);
        ask(steered, speed, state, step, drives)
    }
}

/// Whether the driver drives backwards: the brake alone, at a standstill.
#[must_use]
pub fn is_backwards(controls: Controls, speed: f32) -> bool {
    controls.brake > 0.0 && controls.throttle <= 0.0 && speed < 0.5
}

/// What is asked of the four wheels. In a change of gear the engine does not drive:
/// `drives` is false.
///
/// The rear wheels drive, each by the part of the rear load that it carries. The brakes
/// have 62% at the front. With both pedals released the car slows by itself. At a
/// standstill the brake drives backwards.
#[must_use]
pub fn ask(
    controls: Controls,
    speed: f32,
    state: Option<&VehicleState>,
    step: f32,
    drives: bool,
) -> VehicleDrive {
    let throttle = controls.throttle.clamp(0.0, 1.0);
    let brake = controls.brake.clamp(0.0, 1.0);
    let backwards = is_backwards(controls, speed);
    // Steering takes drive away before the rear breaks out.
    let less = 1.0 - LESS_WHEN_STEERED * controls.steer * controls.steer;
    let forwards = (speed_up(speed) * throttle * less).min((TOP_SPEED - speed) / step);
    let forwards = if drives { forwards } else { forwards.min(0.0) };
    let (drive, braking) = if backwards {
        let back = (REVERSE.1 * brake).min((REVERSE.0 + speed) / step);
        (-back.max(0.0), 0.0)
    } else {
        let stands = throttle <= 0.0 && speed.abs() < 0.5;
        let coast = (COAST.0 + COAST.1 * speed * speed) * (1.0 - throttle);
        let coast = if stands { HOLD } else { coast };
        let braking = if brake > 0.0 {
            SLOW_DOWN.0 * brake
        } else {
            coast
        };
        (forwards.max(-SLOW_DOWN.0), braking)
    };
    let loads = loads(state);
    let rear = (loads[2] + loads[3]).max(f32::MIN_POSITIVE);
    let angles = Turning::steered(controls.steer, speed).wheels();
    let wheel = |index: usize| {
        let is_front = index < 2;
        let braked = if brake > 0.0 && !backwards {
            // By the bias of the brakes, half to each side.
            if is_front {
                SLOW_DOWN.1 / 2.0
            } else {
                (1.0 - SLOW_DOWN.1) / 2.0
            }
        } else {
            loads[index] / (loads.iter().sum::<f32>()).max(f32::MIN_POSITIVE)
        };
        WheelDrive {
            steer: angles[index],
            drive: if is_front {
                0.0
            } else {
                MASS * drive * loads[index] / rear
            },
            brake: MASS * braking * braked,
            grip: 1.0,
        }
    };
    VehicleDrive {
        wheels: (0..4).map(wheel).collect(),
    }
}

/// The load on each wheel. Before the first step, and in the air, the loads at rest.
fn loads(state: Option<&VehicleState>) -> [f32; 4] {
    let mut loads = [0.0; 4];
    let wheels = state.map_or(&[][..], |state| &state.wheels);
    for (load, wheel) in loads.iter_mut().zip(wheels) {
        *load = wheel.load;
    }
    if loads.iter().sum::<f32>() <= 0.0 {
        return [0.215, 0.215, 0.285, 0.285];
    }
    loads
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_and_the_engine_follow_their_tables() {
        assert_eq!((lock(0.0), lock(10.0), lock(86.0)), (32.0, 20.0, 3.0));
        assert!((lock(30.0) - 8.0).abs() < 1.0e-4);
        // The engine has 8.5 m/s² at rest, of which 7.2 are asked for.
        assert_eq!((speed_up(0.0), speed_up(86.0)), (7.2, 0.0));
        assert!((speed_up(60.0) - 2.8).abs() < 1.0e-4);
    }

    #[test]
    fn a_held_key_asks_for_the_tightest_bend_that_the_tyres_hold_and_no_more() {
        assert!((reach(0.0) - 1.0).abs() < 1.0e-6);
        assert!((reach(5.0) - 1.0).abs() < 1.0e-6);
        for speed in [15.0_f32, 25.0, 40.0, 70.0] {
            let pull = speed * speed * Turning::steered(reach(speed), speed).bend;
            let held = GRIP.0 * EARTH;
            assert!(pull > held && pull < 1.15 * held, "{pull} at {speed} m/s");
        }
    }

    #[test]
    fn a_key_turns_the_steering_over_a_third_of_a_second_and_a_tap_turns_it_a_little() {
        let frame = 1.0 / 60.0;
        let mut keys = KeySteering::default();
        let most = reach(25.0);
        // A tap of a twelfth of a second is a correction and not a swerve.
        let tap = (0..5).map(|_| keys.step(1.0, 25.0, frame)).last();
        let tap = tap.expect("five frames") / most;
        assert!((0.15..0.3).contains(&tap), "{tap}");
        let held = (0..20).map(|_| keys.step(1.0, 25.0, frame)).last();
        assert!((held.expect("frames") / most - 1.0).abs() < 1.0e-4);
        // Let go, it is straight after a fifth of a second.
        let back = (0..12).map(|_| keys.step(0.0, 25.0, frame)).last();
        assert!(back.expect("frames").abs() < 1.0e-6);
        // The other key passes the middle and goes on to the other side.
        keys.step(1.0, 25.0, 1.0);
        let other = (0..36).map(|_| keys.step(-1.0, 25.0, frame)).last();
        assert!((other.expect("frames") / most + 1.0).abs() < 1.0e-4);
    }

    #[test]
    fn steering_turns_the_inner_front_wheel_by_the_lock_and_leaves_the_rear_straight() {
        let [left, right, rear_left, rear_right] = Turning::steered(1.0, 0.0).wheels();
        assert!((left.to_degrees() - 32.0).abs() < 0.01, "{left}");
        assert!(right > 0.0 && right < left);
        assert!(rear_left.abs() < 1.0e-6 && rear_right.abs() < 1.0e-6);
        let [left, right, ..] = Turning::steered(-1.0, 0.0).wheels();
        assert!((right.to_degrees() + 32.0).abs() < 0.01 && left < 0.0);
    }

    #[test]
    fn the_rear_wheels_drive_and_the_front_ones_brake_more() {
        let full = Controls {
            throttle: 1.0,
            ..Controls::default()
        };
        let asked = ask(full, 0.0, None, 1.0 / 60.0, true);
        let drive: f32 = asked.wheels.iter().map(|wheel| wheel.drive).sum();
        assert!((drive - MASS * 7.2).abs() < 0.5, "{drive}");
        assert_eq!((asked.wheels[0].drive, asked.wheels[1].drive), (0.0, 0.0));
        // At full lock a quarter of it is left.
        let turned = Controls { steer: 1.0, ..full };
        let drive: f32 = ask(turned, 0.0, None, 1.0 / 60.0, true)
            .wheels
            .iter()
            .map(|w| w.drive)
            .sum();
        assert!((drive - MASS * 1.8).abs() < 0.5, "{drive}");
        // The brakes: 10.5 m/s², 62% of it at the front.
        let braking = Controls {
            brake: 1.0,
            ..Controls::default()
        };
        let asked = ask(braking, 30.0, None, 1.0 / 60.0, true);
        let all: f32 = asked.wheels.iter().map(|wheel| wheel.brake).sum();
        let front = asked.wheels[0].brake + asked.wheels[1].brake;
        assert!((all - MASS * 10.5).abs() < 0.5 && (front / all - 0.62).abs() < 1.0e-4);
    }

    #[test]
    fn the_car_does_not_pass_its_top_speed_and_coasts_down_by_itself() {
        let full = Controls {
            throttle: 1.0,
            ..Controls::default()
        };
        let over = ask(full, TOP_SPEED + 0.5, None, 1.0 / 60.0, true);
        assert!(over.wheels[2].drive < 0.0);
        // Nothing held at 30 m/s: 0.55 + 0.00045 * 900 = 0.955 m/s².
        let asked = ask(Controls::default(), 30.0, None, 1.0 / 60.0, true);
        let all: f32 = asked.wheels.iter().map(|wheel| wheel.brake).sum();
        assert!((all - MASS * 0.955).abs() < 0.5, "{all}");
        // In a change of gear the engine does not drive.
        let cut = ask(full, 20.0, None, 1.0 / 60.0, false);
        assert_eq!(cut.wheels[2].drive, 0.0);
        // At a standstill with nothing held the car is held.
        let held = ask(Controls::default(), 0.0, None, 1.0 / 60.0, true);
        let all: f32 = held.wheels.iter().map(|wheel| wheel.brake).sum();
        assert!((all - MASS * 4.0).abs() < 0.5, "{all}");
        // The brake at a standstill drives backwards.
        let back = Controls {
            brake: 1.0,
            ..Controls::default()
        };
        let asked = ask(back, 0.0, None, 1.0 / 60.0, true);
        assert!(asked.wheels[2].drive < 0.0 && asked.wheels[0].brake == 0.0);
    }
}
