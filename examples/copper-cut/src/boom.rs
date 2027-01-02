//! The rigs of the camera that follow the car, the look around it, and the boom, which
//! shortens before something solid.
//!
//! The numbers of the rigs are measured from the road under the middle between the axles,
//! at rest and at 30 m/s.

use vibe_engine::core::CursorGrab;
use vibe_engine::ecs::{Entity, Res, ResMut};
use vibe_engine::input::Gamepads;
use vibe_engine::physics::{ColliderShape, PhysicsWorld, QueryFilter};
use vibe_engine::prelude::*;

use crate::gamepad::Asked;
use crate::pointer::moved;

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
    /// How far to a side of the car it is, in metres.
    pub aside: f32,
    /// The seconds in which its place and its heading follow.
    pub times: (f32, f32),
}

/// Near behind the car: the road from 5 m before the nose over the roof. The heading follows
/// late, so that the flank shows in a bend.
pub const NEAR: Rig = Rig {
    back: (5.60, 5.60),
    up: (2.05, 2.05),
    down: 6.0,
    view: (55.0, 60.0),
    ahead: 13.0,
    aside: 0.0,
    times: (0.08, 0.20),
};
/// Far and high behind the car: the road and its next bend, with the car small in it.
pub const FAR: Rig = Rig {
    back: (10.50, 10.50),
    up: (4.60, 4.60),
    down: 10.0,
    view: (50.0, 50.0),
    ahead: 14.0,
    aside: 0.0,
    times: (0.12, 0.30),
};
/// Before a front corner of the car, looking back at it.
pub const FRONT: Rig = Rig {
    back: (-5.20, -5.20),
    up: (1.10, 1.10),
    down: -5.5,
    view: (40.0, 40.0),
    ahead: 0.0,
    aside: 2.40,
    times: (0.10, 0.25),
};
/// The speed from which a rig is at its second numbers, in m/s.
pub const FAST: f32 = 30.0;
/// The radius of the ball that is moved along the boom, in metres: the camera is never
/// nearer to something solid.
pub const BALL: f32 = 0.25;
/// How far before what it meets the ball stops, in metres.
pub const SHORT: f32 = 0.05;
/// How far over the road under the car the boom starts, in metres.
pub const HUB: f32 = 0.88;
/// The seconds in which a boom that was shortened goes out again on a free way.
pub const OUT: f32 = 0.4;
/// How long before the car is there the boom looks at the way of the car, in seconds.
pub const SOON: f32 = 0.3;
/// How fast a boom goes in and out, in m/s: 0.17 m in a frame of a sixtieth of a second.
/// Only before something solid that is there already it goes in at once.
pub const PACE: f32 = 10.0;
/// Near the car it goes slower, at most so many times its distance from it in a second: else the
/// car whirls through the picture. It is 2.1 degrees in a frame.
const NEARER: f32 = 2.2;
/// A boom that is shorter than this lifts the camera over the roof, in metres: by how much,
/// and over how many metres of its length it does so.
const LIFTS: (f32, f32, f32) = (3.0, 1.2, 2.0);
/// The camera is not nearer to the ground under it than this, in metres.
pub const OVER_GROUND: f32 = 0.42;
/// From how far over the camera the ground under it is looked for, in metres.
const LOOKS_DOWN: f32 = 0.8;
/// How often the length is halved in the search for the longest boom that goes past
/// something between its last place and this one: to within 0.1 m of 11.
const HALVED: u32 = 7;
/// What was seen of the way ahead is kept in so many parts of [`SOON`], and one more.
const KEPT: usize = 7;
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
    /// How far to the right of the car it is, in metres.
    pub aside: f32,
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
            aside: self.aside,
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
        let aside = heading.cross(Vec3::Y) * self.aside;
        let up = Vec3::Y * (self.up + rises.0 * along + lifted);
        let eye = -heading * self.back + aside + up;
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

/// The way of a boom: from over the car, for some views around a corner, to the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    /// Where it starts, over the road under the car.
    pub hub: Vec3,
    /// The corner that it goes around.
    pub corner: Option<Vec3>,
    /// Where the camera is on a free way.
    pub end: Vec3,
}

impl Way {
    /// How long its two parts are, in metres.
    fn parts(&self) -> (f32, f32) {
        let corner = self.corner.unwrap_or(self.hub);
        (self.hub.distance(corner), corner.distance(self.end))
    }

    /// How long it is, in metres.
    #[must_use]
    pub fn long(&self) -> f32 {
        let (first, second) = self.parts();
        first + second
    }

    /// The point that is so many metres along it.
    #[must_use]
    pub fn at(&self, along: f32) -> Vec3 {
        let (first, second) = self.parts();
        let corner = self.corner.unwrap_or(self.hub);
        if along < first {
            self.hub.lerp(corner, along / first)
        } else {
            corner.lerp(self.end, ((along - first) / second.max(1.0e-4)).min(1.0))
        }
    }

    /// How far a ball goes along it before something solid, in metres.
    #[must_use]
    pub fn is_free(&self, world: &PhysicsWorld, car: Entity) -> f32 {
        let (first, second) = self.parts();
        let corner = self.corner.unwrap_or(self.hub);
        if self.corner.is_some() {
            let (part, _) = free(world, car, self.hub, corner);
            if part < 1.0 {
                return part * first;
            }
        }
        first + free(world, car, corner, self.end).0 * second
    }

    /// The most of its first `long` metres that a ball comes to on a straight way from
    /// `before`, where the camera was: nearer to the car until that way is free. At the car it
    /// is, since the boom was free there a frame ago.
    fn is_open_from(&self, before: Vec3, long: f32, (world, car): (&PhysicsWorld, Entity)) -> f32 {
        let is_met = |long: f32| free(world, car, before, self.at(long)).1.is_some();
        if !is_met(long) {
            return long;
        }
        let (mut open, mut shut) = (0.0, long);
        for _ in 0..HALVED {
            let middle = f32::midpoint(open, shut);
            if is_met(middle) {
                shut = middle;
            } else {
                open = middle;
            }
        }
        open
    }

    /// The same way with the car elsewhere, and turned to the left by an angle in radians.
    pub(crate) fn moved(&self, by: Vec3, turn: f32) -> Self {
        let turn = Quat::from_rotation_y(turn);
        let place = |at: Vec3| self.hub + by + turn * (at - self.hub);
        Self {
            hub: self.hub + by,
            corner: self.corner.map(place),
            end: place(self.end),
        }
    }

    /// The way with its end high enough over the ground under it.
    pub(crate) fn over_ground(mut self, world: &PhysicsWorld, car: Entity) -> Self {
        self.end = lifted(world, car, self.end);
        self
    }
}

/// A place of the camera, lifted where the ground under it is nearer than [`OVER_GROUND`].
fn lifted(world: &PhysicsWorld, car: Entity, eye: Vec3) -> Vec3 {
    let filter = QueryFilter::new().excluding(car).without_sensors();
    let from = eye + Vec3::Y * LOOKS_DOWN;
    let reach = LOOKS_DOWN + OVER_GROUND;
    let ground = world.ray_cast_filtered(from, Vec3::NEG_Y, reach, true, &filter);
    ground.map_or(eye, |hit| eye + Vec3::Y * (reach - hit.distance))
}

/// How far the boom will be free, as it was seen ahead: the least part of its length in each
/// piece of the last [`SOON`]. A trunk that was seen ahead is still to come until then.
#[derive(Debug, Clone, Copy)]
struct Ahead {
    least: [f32; KEPT],
    /// The piece that is filled now, and how long it was, in seconds.
    now: usize,
    filled: f32,
}

impl Default for Ahead {
    fn default() -> Self {
        Self {
            least: [1.0; KEPT],
            now: 0,
            filled: 0.0,
        }
    }
}

impl Ahead {
    /// Keeps what was seen in a frame, and gives the least of what is still to come.
    fn see(&mut self, part: f32, seconds: f32) -> f32 {
        let piece = SOON / (KEPT - 1) as f32;
        self.filled += seconds;
        while self.filled >= piece {
            self.filled -= piece;
            self.now = (self.now + 1) % KEPT;
            self.least[self.now] = 1.0;
        }
        self.least[self.now] = self.least[self.now].min(part);
        self.least.iter().copied().fold(1.0, f32::min)
    }
}

/// When the boom looks at where it will be, in seconds from now.
pub const LOOKS: [f32; 3] = [SOON / 3.0, SOON * 2.0 / 3.0, SOON];

/// How a car goes: its velocity in m/s, and how fast it turns to the left, in radians a
/// second. And how far the boom will have turned about it, which follows the car late.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Going {
    /// Its velocity.
    pub velocity: Vec3,
    /// How fast it turns.
    pub turn: f32,
    /// How far the boom turns to the left until each of [`LOOKS`], in radians.
    pub boom: [f32; 3],
}

/// The boom of the camera: what it keeps from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Boom {
    /// How long it is, in metres.
    long: Option<f32>,
    /// Where the camera was, before it was lifted.
    eye: Option<Vec3>,
    /// What it saw ahead.
    ahead: Ahead,
    /// How much shorter it is than on a free way, in metres.
    pub short: f32,
}

impl Boom {
    /// Forgets where the camera was, for when the car or the camera is put somewhere.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Where the camera is in this frame, for how the car is `going`. `seconds` is the length
    /// of the frame.
    ///
    /// The boom looks at where it is now and at where it will be in [`SOON`], so that it
    /// begins to shorten before it must, at [`PACE`]. Before something that is in its way
    /// now it shortens at once. Something that came between the last place and this one, off
    /// the line of the boom, shortens it too: the camera goes before it, not through it.
    pub fn eye(
        &mut self,
        (world, car): (&PhysicsWorld, Entity),
        way: Way,
        going: Going,
        seconds: f32,
    ) -> Vec3 {
        let way = way.over_ground(world, car);
        let full = way.long();
        let free_now = way.is_free(world, car);
        let now = match self.eye {
            Some(before) => way.is_open_from(before, free_now, (world, car)),
            None => free_now,
        };
        // Where the car will be, as far as it can go there. On the way it turns by half.
        let part = LOOKS.iter().zip(going.boom).map(|(after, turned)| {
            let half = Quat::from_rotation_y(going.turn * after / 2.0);
            let step = half * going.velocity * *after;
            let step = step * free(world, car, way.hub, way.hub + step).0;
            let soon = way.moved(step, turned).over_ground(world, car);
            soon.is_free(world, car) / soon.long().max(1.0e-4)
        });
        let part = part.fold(1.0, f32::min);
        let wanted = now.min(self.ahead.see(part, seconds) * full);
        let near = self.eye.map_or(full, |eye| eye.distance(way.hub));
        let most = PACE.min(NEARER * near) * seconds;
        let long = match self.long {
            None => now,
            Some(long) if wanted < long => (long - most).max(wanted).min(now),
            Some(long) => {
                let out = 1.0 - (-seconds / OUT).exp();
                (long + ((wanted - long) * out).min(most)).min(now)
            }
        };
        let eye = way.at(long);
        (self.long, self.eye, self.short) = (Some(long), Some(eye), full - long);
        let part = ((LIFTS.0 - long) / LIFTS.2).clamp(0.0, 1.0);
        let up = Vec3::Y * LIFTS.1 * part;
        let eye = eye + up * free(world, car, eye, eye + up).0;
        lifted(world, car, eye)
    }
}

/// Turns the look around the car: with the mouse while one of its buttons is held, with the
/// right stick of a gamepad, to a side while Q or E is held, and behind while both are.
pub fn look_around(
    time: Res<Time>,
    (mouse, grab): (Res<Mouse>, Res<CursorGrab>),
    (keyboard, pads): (Res<Keyboard>, Res<Gamepads>),
    mut chase: ResMut<crate::chase::Chase>,
) {
    let is_held = mouse.pressed(MouseButton::Left) || mouse.pressed(MouseButton::Right);
    let side = match (keyboard.pressed(KeyCode::Q), keyboard.pressed(KeyCode::E)) {
        (true, true) => 2,
        (true, false) => -1,
        (false, true) => 1,
        (false, false) => 0,
    };
    let seconds = time.delta_secs();
    let drag = is_held.then(|| moved(&mouse, &grab));
    let drag = drag.or_else(|| Asked::of(&pads).drag(seconds));
    chase.look.step(drag, side, seconds);
}

#[cfg(test)]
mod tests;
