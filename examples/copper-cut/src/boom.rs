//! The camera behind the car: its two rigs, the look around the car, and its boom, which
//! shortens before something solid.
//!
//! The numbers of the rigs are the designer's (the chase ruling of the Fern Weir review):
//! measured from the road under the middle between the axles, at rest and at 30 m/s, so
//! that the roof, both shoulders and the lane out to 60 m are in the picture.

use vibe_engine::ecs::{Entity, Res, ResMut};
use vibe_engine::physics::{ColliderShape, PhysicsWorld, QueryFilter};
use vibe_engine::prelude::*;

/// A place of the camera behind the car.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rig {
    /// How far behind the middle of the car it is, at rest and from 30 m/s on, in metres.
    pub back: (f32, f32),
    /// How far over the road under the car, at rest and from 30 m/s on, in metres.
    pub up: (f32, f32),
    /// How far it looks down, in degrees.
    pub down: f32,
    /// Its angle of view from top to bottom, at rest and from 30 m/s on, in degrees.
    pub view: (f32, f32),
    /// How far before the car the point is that it looks at, in metres.
    pub ahead: f32,
}

/// The rig of the drive: the whole car under the middle of the picture, the road from 5 m
/// before it to the horizon over its roof.
pub const DRIVE: Rig = Rig {
    back: (7.35, 7.65),
    up: (3.20, 3.30),
    down: 8.5,
    view: (50.0, 52.0),
    ahead: 13.0,
};
/// The far rig: a metre farther and half a metre higher, for a road that turns much.
pub const FAR: Rig = Rig {
    back: (8.40, 8.85),
    up: (3.70, 4.00),
    down: 9.5,
    view: (50.0, 52.0),
    ahead: 14.0,
};
/// The speed from which a rig is at its second numbers, in m/s.
pub const FAST: f32 = 30.0;
/// The seconds in which the place and the heading of the camera follow.
pub const TIMES: (f32, f32) = (0.05, 0.09);
/// The radius of the ball that is moved along the boom, in metres: the camera is never
/// nearer to something solid.
pub const BALL: f32 = 0.25;
/// How far before what it meets the ball stops, in metres.
pub const SHORT: f32 = 0.05;
/// How far over the road under the car the boom starts, in metres.
pub const HUB: f32 = 0.88;
/// The seconds in which a boom that was shortened goes out again on a free way.
pub const OUT: f32 = 0.4;
/// By how much a boom shortens for something that came between its last place and this
/// one, and how many times at most.
const NEARER: (f32, u32) = (0.75, 8);
/// The seconds in which the look around the car returns, and in which it goes to a side.
const RETURNS: (f32, f32) = (0.25, 0.12);
/// How far a look turns for a unit of the mouse, in radians.
const TURN: f32 = 0.005;
/// How far up and down a look goes, in radians.
const TILT: (f32, f32) = (-0.12, 0.6);

/// A rig at a speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// How far behind the middle of the car the camera is, in metres.
    pub back: f32,
    /// How far over the road under the car, in metres.
    pub up: f32,
    /// How far before the car it looks, in metres.
    pub ahead: f32,
    /// How far over the road under the car the point is that it looks at, in metres.
    pub aim: f32,
    /// Its angle of view from top to bottom, in degrees.
    pub view: f32,
}

impl Rig {
    /// The rig at a speed in m/s.
    #[must_use]
    pub fn at(&self, speed: f32) -> Reach {
        let part = (speed / FAST).clamp(0.0, 1.0);
        let between = |pair: (f32, f32)| pair.0 + (pair.1 - pair.0) * part;
        let (back, up) = (between(self.back), between(self.up));
        Reach {
            back,
            up,
            ahead: self.ahead,
            aim: up - (back + self.ahead) * self.down.to_radians().tan(),
            view: between(self.view),
        }
    }
}

impl Reach {
    /// Where the camera is from the road under the car, and where it looks from there.
    /// `heading` is level and of length one. `rises` says how much higher the road is where
    /// the camera is and where it looks than under the car.
    #[must_use]
    pub fn boom(&self, heading: Vec3, rises: (f32, f32), look: &Look) -> (Vec3, Vec3) {
        // A look to a side leaves the road behind and before the car: its heights do not
        // go with it.
        let along = look.yaw.cos().max(0.0);
        let turned = Quat::from_rotation_y(-look.yaw);
        let lifted = self.back * look.pitch.tan();
        let eye = -heading * self.back + Vec3::Y * (self.up + rises.0 * along + lifted);
        let aim = heading * self.ahead + Vec3::Y * (self.aim + rises.1 * along);
        (turned * eye, turned * aim)
    }
}

/// The look around the car: how far the camera is turned about it to the right, and lifted,
/// in radians.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Look {
    /// To the right about the car.
    pub yaw: f32,
    /// Up.
    pub pitch: f32,
}

impl Look {
    /// One frame. `drag` is how far the mouse moved to the right and down while a button
    /// is held. `side` is the side that is asked for by a key: -1 the left, 1 the right, 2
    /// behind, 0 none. Without either the look returns to where the car goes.
    pub fn step(&mut self, drag: Option<(f32, f32)>, side: i8, seconds: f32) {
        let part = |time: f32| 1.0 - (-seconds / time).exp();
        if let Some((right, down)) = drag {
            self.yaw += right * TURN;
            self.pitch = (self.pitch + down * TURN).clamp(TILT.0, TILT.1);
        } else {
            let quarter = std::f32::consts::FRAC_PI_2;
            let (to, time) = match side {
                0 => (0.0, RETURNS.0),
                2 => (2.0 * quarter * self.yaw.signum(), RETURNS.1),
                side => (f32::from(side) * quarter, RETURNS.1),
            };
            self.yaw += (to - self.yaw) * part(time);
            self.pitch -= self.pitch * part(time);
        }
        // Half a turn to either side is the same place: the way back is the shorter one.
        let turn = std::f32::consts::TAU;
        self.yaw = (self.yaw + turn / 2.0).rem_euclid(turn) - turn / 2.0;
    }
}

/// The part of the way from a point to another that a ball of the radius [`BALL`] goes
/// before it is [`SHORT`] from something solid, the car left out: 1 on a free way. And
/// where it would touch.
#[must_use]
pub fn free(world: &PhysicsWorld, car: Entity, from: Vec3, to: Vec3) -> (f32, Option<Vec3>) {
    let way = to - from;
    let long = way.length();
    if long < 1.0e-4 {
        return (1.0, None);
    }
    let filter = QueryFilter::new().excluding(car).without_sensors();
    let ball = ColliderShape::sphere(BALL);
    let Some(hit) = world.shape_cast(&ball, from, Quat::IDENTITY, way, long, &filter) else {
        return (1.0, None);
    };
    (
        ((hit.distance - SHORT) / long).clamp(0.0, 1.0),
        Some(hit.point),
    )
}

/// The boom of the camera: what it keeps from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Boom {
    /// The part of its length that it has.
    part: Option<f32>,
    /// Where the camera was.
    eye: Option<Vec3>,
}

impl Boom {
    /// Forgets where the camera was, for when the car or the camera is put somewhere.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Where the camera is in this frame, for where it would be on a free way. `datum` is
    /// the road under the car, and `seconds` the length of the frame.
    ///
    /// The boom shortens at once and goes out again in [`OUT`] seconds. Something that came
    /// between the last place and this one, off the line of the boom, shortens it too: the
    /// camera goes before it, not through it.
    pub fn eye(
        &mut self,
        world: &PhysicsWorld,
        car: Entity,
        (datum, wanted): (Vec3, Vec3),
        seconds: f32,
    ) -> Vec3 {
        let hub = datum + Vec3::Y * HUB;
        let (mut reach, _) = free(world, car, hub, wanted);
        if let Some(before) = self.eye {
            // Nearer to the car until the way from the last place is free: at the car it
            // is, since the boom was free there a frame ago.
            let is_met = |reach: f32| free(world, car, before, hub + (wanted - hub) * reach).1;
            let mut tries = 0;
            while tries < NEARER.1 && is_met(reach).is_some() {
                reach *= NEARER.0;
                tries += 1;
            }
        }
        let out = 1.0 - (-seconds / OUT).exp();
        let part = match self.part {
            Some(part) if reach > part => part + (reach - part) * out,
            _ => reach,
        };
        let eye = hub + (wanted - hub) * part;
        (self.part, self.eye) = (Some(part), Some(eye));
        eye
    }
}

/// Turns the look around the car: with the mouse while one of its buttons is held, to a
/// side while Q or E is held, and behind while both are.
pub fn look_around(
    time: Res<Time>,
    mouse: Res<Mouse>,
    keyboard: Res<Keyboard>,
    mut chase: ResMut<crate::chase::Chase>,
) {
    let is_held = mouse.pressed(MouseButton::Left) || mouse.pressed(MouseButton::Right);
    let side = match (keyboard.pressed(KeyCode::Q), keyboard.pressed(KeyCode::E)) {
        (true, true) => 2,
        (true, false) => -1,
        (false, true) => 1,
        (false, false) => 0,
    };
    let drag = is_held.then(|| mouse.delta());
    chase.look.step(drag, side, time.delta_secs());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rig_of_the_drive_is_where_its_sheet_has_it() {
        let (rest, fast) = (DRIVE.at(0.0), DRIVE.at(45.0));
        assert_eq!((rest.back, rest.up, rest.view), (7.35, 3.20, 50.0));
        assert_eq!((fast.back, fast.up, fast.view), (7.65, 3.30, 52.0));
        let half = DRIVE.at(15.0);
        assert!((half.back - 7.5).abs() < 1.0e-5 && (half.view - 51.0).abs() < 1.0e-5);
        // It looks down 8.5 degrees: at a point 13 m before the car, 0.16 m over the road.
        let (eye, aim) = rest.boom(Vec3::NEG_Z, (0.0, 0.0), &Look::default());
        assert_eq!(eye, Vec3::new(0.0, 3.20, 7.35));
        let down = ((eye.y - aim.y) / (eye.z - aim.z)).atan().to_degrees();
        assert!((down - 8.5).abs() < 1.0e-3, "{down}");
        assert!((aim.y - 0.159).abs() < 0.002, "{}", aim.y);
        // The far rig is farther and higher, and looks down a degree more.
        let (eye, aim) = FAR.at(30.0).boom(Vec3::NEG_Z, (0.0, 0.0), &Look::default());
        assert_eq!(eye, Vec3::new(0.0, 4.00, 8.85));
        let down = ((eye.y - aim.y) / (eye.z - aim.z)).atan().to_degrees();
        assert!((down - 9.5).abs() < 1.0e-3, "{down}");
    }

    #[test]
    fn on_a_hill_the_camera_keeps_its_height_over_the_road_under_it() {
        // The road is 0.5 m lower behind the car and 0.9 m higher where the camera looks.
        let (eye, aim) = DRIVE
            .at(0.0)
            .boom(Vec3::NEG_Z, (-0.5, 0.9), &Look::default());
        assert!((eye.y - 2.70).abs() < 1.0e-5);
        assert!((aim.y - (DRIVE.at(0.0).aim + 0.9)).abs() < 1.0e-5);
    }

    #[test]
    fn a_look_goes_around_the_car_and_returns() {
        let mut look = Look::default();
        // The mouse 300 units to the right with a button held: 86 degrees to the right.
        look.step(Some((300.0, 0.0)), 0, 1.0 / 60.0);
        assert!((look.yaw - 1.5).abs() < 1.0e-5);
        // The camera is then at the left of the car and looks over it to its right.
        let (eye, aim) = DRIVE.at(0.0).boom(Vec3::NEG_Z, (0.0, 0.0), &look);
        assert!(eye.x < -7.0 && aim.x > 12.0, "{eye} {aim}");
        assert!((eye.y - 3.20).abs() < 1.0e-5);
        // Let go, it is back within a degree after a second and a half.
        for _ in 0..90 {
            look.step(None, 0, 1.0 / 60.0);
        }
        assert!(look.yaw.abs() < 0.01, "{}", look.yaw);
        // A key looks to a side in a third of a second, and both keys behind.
        for _ in 0..30 {
            look.step(None, -1, 1.0 / 60.0);
        }
        assert!((look.yaw + std::f32::consts::FRAC_PI_2).abs() < 0.15);
        for _ in 0..40 {
            look.step(None, 2, 1.0 / 60.0);
        }
        assert!((look.yaw.abs() - std::f32::consts::PI).abs() < 0.1);
        // Up and down have their ends.
        look.step(Some((0.0, 1.0e4)), 0, 1.0 / 60.0);
        assert!((look.pitch - TILT.1).abs() < 1.0e-6);
    }
}
