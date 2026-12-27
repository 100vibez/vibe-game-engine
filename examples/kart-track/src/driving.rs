//! From the hands and feet of the driver to what is asked of each wheel.

use vibe_engine::physics::{VehicleDrive, VehicleState, WheelDrive};

use crate::exact::{angle, tangent};
use crate::kart::{DECK_GRIP, DRIFT_GRIP, FRONT_TRACK, MASS, REAR_TRACK, WHEELBASE};

/// The speed that the kart reaches by itself, in m/s.
pub const TOP_SPEED: f32 = 22.0;
/// How fast it speeds up at full throttle, in m/s².
pub const SPEED_UP: f32 = 7.0;
/// How fast it slows down at full brake, in m/s².
pub const SLOW_DOWN: f32 = 10.0;
/// How fast it slows down by itself with no throttle, in m/s².
const COAST: f32 = 1.6;
/// The time in which a key brings the steering from the middle to its end, in seconds.
pub const KEY_TIME: f32 = 0.2;
/// How far the inner front wheel turns at full steering, in degrees, by the speed in m/s.
const LOCK: [(f32, f32); 10] = [
    (0.0, 33.4),
    (8.0, 21.5),
    (10.0, 13.1),
    (12.0, 8.9),
    (15.0, 5.6),
    (17.0, 4.3),
    (20.0, 3.04),
    (22.0, 2.54),
    (25.0, 1.94),
    (28.0, 1.56),
];

/// What the driver does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Controls {
    /// The steering, from -1 at full right to 1 at full left.
    pub steer: f32,
    /// The throttle, from 0 to 1.
    pub throttle: f32,
    /// The brake, from 0 to 1.
    pub brake: f32,
    /// Whether the drift button is held.
    pub drift: bool,
}

/// The point that the kart turns about, as the wheels are set for it.
///
/// Every wheel is turned so that it rolls on a circle about one point. `bend` is one over
/// the distance of that point to the left of the middle line of the kart, in 1/m: zero
/// goes straight, negative turns right. `ahead` is how far the point is before the middle
/// of the kart, as a part of that distance. With the point beside the rear axle the rear
/// wheels are straight and the kart turns as a car does. With the point further ahead the
/// kart goes around the bend with its nose turned in: a drift.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Turning {
    /// One over the distance of the point to the left, in 1/m.
    pub bend: f32,
    /// How far the point is ahead of the middle of the kart, over that distance.
    pub ahead: f32,
}

impl Turning {
    /// The turning of the steering alone, at a speed: the inner front wheel turns by the
    /// lock of that speed times the steering, and the rear wheels stay straight.
    #[must_use]
    pub fn steered(steer: f32, speed: f32) -> Self {
        let inner = (lock(speed) * steer.abs().min(1.0)).to_radians();
        if inner < 1.0e-5 {
            return Self::default();
        }
        // The inner front wheel is on a circle of wheelbase over tangent about the point,
        // and half a track nearer to it than the middle line.
        let side = WHEELBASE / tangent(inner) + FRONT_TRACK / 2.0;
        Self::around((1.0 / side).copysign(steer))
    }

    /// The turning of a kart that goes around with a bend, in 1/m and positive to the
    /// left, with its rear wheels straight: the point that it turns about is on the line
    /// of its rear axle.
    #[must_use]
    pub fn around(bend: f32) -> Self {
        Self {
            bend,
            ahead: -(WHEELBASE / 2.0) * bend,
        }
    }

    /// Part of the way from this turning to another.
    #[must_use]
    pub fn towards(self, other: Self, part: f32) -> Self {
        Self {
            bend: self.bend + (other.bend - self.bend) * part,
            ahead: self.ahead + (other.ahead - self.ahead) * part,
        }
    }

    /// The angle of a wheel that is `right` metres to the right and `forward` metres
    /// before the middle of the kart, in radians. Positive turns it to the left.
    #[must_use]
    pub fn wheel(self, right: f32, forward: f32) -> f32 {
        angle((forward * self.bend - self.ahead) / (right * self.bend + 1.0))
    }

    /// The angles of the four wheels: front left, front right, rear left, rear right.
    #[must_use]
    pub fn wheels(self) -> [f32; 4] {
        let (front, rear, axle) = (FRONT_TRACK / 2.0, REAR_TRACK / 2.0, WHEELBASE / 2.0);
        [
            self.wheel(-front, axle),
            self.wheel(front, axle),
            self.wheel(-rear, -axle),
            self.wheel(rear, -axle),
        ]
    }
}

/// How far the inner front wheel turns at full steering, in degrees, at a speed in m/s.
#[must_use]
pub fn lock(speed: f32) -> f32 {
    let speed = speed.clamp(LOCK[0].0, LOCK[LOCK.len() - 1].0);
    let after = LOCK
        .iter()
        .position(|key| key.0 >= speed)
        .unwrap_or(0)
        .max(1);
    let (from, to) = (LOCK[after - 1], LOCK[after]);
    from.1 + (to.1 - from.1) * ((speed - from.0) / (to.0 - from.0))
}

/// What is asked of the four wheels in a step.
///
/// The throttle asks for 7 m/s² until the kart goes at its top speed, and holds it there
/// when a slope would make it faster. The brake asks for 10 m/s². Without throttle the
/// kart slows by itself at 1.6 m/s². Each wheel gets the part of the force that it carries
/// of the weight, so that all four tyres are used alike. `speed` is the speed of the kart
/// along its nose and `step` the length of a step in seconds.
#[must_use]
pub fn ask(
    controls: Controls,
    turning: Turning,
    grip: f32,
    speed: f32,
    state: Option<&VehicleState>,
    step: f32,
) -> VehicleDrive {
    let throttle = controls.throttle.clamp(0.0, 1.0);
    let brake = controls.brake.clamp(0.0, 1.0);
    // No more than what brings the kart to its top speed in this step; less than nothing
    // when it is faster.
    let speed_up = (SPEED_UP * throttle)
        .min((TOP_SPEED - speed) / step)
        .max(-SLOW_DOWN);
    let slow_down = (SLOW_DOWN * brake + COAST * (1.0 - throttle)).min(SLOW_DOWN);
    let shares = shares(state);
    let angles = turning.wheels();
    let wheel = |index: usize| WheelDrive {
        steer: angles[index],
        drive: MASS * speed_up * shares[index],
        brake: MASS * slow_down * shares[index],
        grip,
    };
    VehicleDrive {
        wheels: (0..4).map(wheel).collect(),
    }
}

/// The part of the weight that each wheel carries. A quarter each when none is known.
fn shares(state: Option<&VehicleState>) -> [f32; 4] {
    let mut loads = [0.0; 4];
    let wheels = state.map_or(&[][..], |state| &state.wheels);
    for (load, wheel) in loads.iter_mut().zip(wheels) {
        *load = wheel.load;
    }
    let all: f32 = loads.iter().sum();
    if all <= 0.0 {
        return [0.25; 4];
    }
    loads.map(|load| load / all)
}

/// The grip that is asked of the tyres, as a part of that of the tune: more in a drift.
#[must_use]
pub fn grip_in_drift(part: f32) -> f32 {
    1.0 + (DRIFT_GRIP / DECK_GRIP - 1.0) * part
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_follows_its_table() {
        assert_eq!(lock(0.0), 33.4);
        assert_eq!(lock(22.0), 2.54);
        assert!((lock(9.0) - 17.3).abs() < 1.0e-4);
        assert_eq!(lock(40.0), 1.56);
    }

    #[test]
    fn steering_turns_the_inner_front_wheel_by_the_lock_and_leaves_the_rear_straight() {
        let turning = Turning::steered(1.0, 0.0);
        let [left, right, rear_left, rear_right] = turning.wheels();
        assert!((left.to_degrees() - 33.4).abs() < 0.01, "{left}");
        assert!(right > 0.0 && right < left);
        assert!(rear_left.abs() < 1.0e-6 && rear_right.abs() < 1.0e-6);
        // To the right it is the mirror.
        let [left, right, ..] = Turning::steered(-1.0, 0.0).wheels();
        assert!((right.to_degrees() + 33.4).abs() < 0.01 && left < 0.0);
        assert_eq!(Turning::steered(0.0, 10.0).wheels(), [0.0; 4]);
    }

    #[test]
    fn each_wheel_gets_the_part_of_the_force_that_it_carries() {
        let full = Controls {
            throttle: 1.0,
            ..Controls::default()
        };
        let asked = ask(full, Turning::default(), 1.0, 0.0, None, 1.0 / 60.0);
        let drive: f32 = asked.wheels.iter().map(|wheel| wheel.drive).sum();
        assert!((drive - MASS * SPEED_UP).abs() < 1.0e-2);
        // At the top speed nothing more is asked, and over it the kart is held back.
        let at_top = ask(full, Turning::default(), 1.0, TOP_SPEED, None, 1.0 / 60.0);
        assert_eq!(at_top.wheels[0].drive, 0.0);
        let over = ask(
            full,
            Turning::default(),
            1.0,
            TOP_SPEED + 0.01,
            None,
            1.0 / 60.0,
        );
        assert!(over.wheels[0].drive < 0.0);
    }
}
