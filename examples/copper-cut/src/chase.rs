//! The camera of the drive: it goes through the views of [`crate::views`], or stands at a
//! fixed eye. [`Chase::shot`] says where it is in a frame, for the game and for its tests.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use vibe_engine::core::{Pose, StepPoses};
use vibe_engine::ecs::{Entity, OptionalRes, Query, Res, ResMut, Without};
use vibe_engine::physics::{PhysicsWorld, Velocity};
use vibe_engine::prelude::*;

use crate::boom::{Boom, Going, Look, Reach, Rig, Way, HUB, LOOKS};
use crate::game::Car;
use crate::rise::Rise;
use crate::road::Course;
use crate::shown::InView;
use crate::views::{Mount, OnBody, View};

pub use crate::eyes::{looking, stands, Check, Eye, CHECKS};

/// How much of the way from where the car goes to where its nose points the camera looks.
const TO_NOSE: f32 = 0.45;
/// The speeds forward at which the way that the car goes begins to count for the heading, and
/// from which it counts whole, in m/s.
const GOES: (f32, f32) = (1.0, 4.0);
/// How much of the lean of the car the camera takes.
const LEAN: f32 = 0.25;
/// The camera low behind a wheel comes there around a point behind the middle of the tail:
/// this high over the road, in metres.
const AROUND: f32 = 0.75;
/// A side of the car has more room for the camera when its way there is longer by this, in
/// metres. Else the side with more road has it.
const ROOM: f32 = 0.3;
/// How long the name of a view is shown when it is chosen, in seconds.
pub const NAMED: f32 = 1.5;
/// The eye of the driver in the car: to the right of its middle, over the road, and
/// behind the middle of the axles, in metres. Its angle of view, in degrees. And the
/// seconds in which its height over the road follows a shock up or down.
pub const SEAT: (Vec3, f32, f32) = (Vec3::new(-0.36, 1.02, 0.18), 58.0, 0.04);
/// How far the eye of the driver looks down from the axis of the body, in degrees.
///
/// The eye is 1.02 m over the road and the top of the dash is 7 degrees under it, so on a
/// level road the road is seen from 8.3 m ahead of the eye to the horizon: a band of 7
/// degrees between the dash and the horizon, whatever the eye looks at. Looking along the
/// axis puts that band at the middle of the picture with sky over it. Looking down 9
/// degrees puts the horizon a third from the top and the top of the rim of the wheel at
/// about 60% of the height, with the dial and the hands under it.
pub const SEAT_DOWN: f32 = 9.0;

/// What the camera keeps from frame to frame.
#[derive(Debug, Clone, Copy)]
pub struct Chase {
    /// Where it looks along the ground, of length one. Zero before the first frame.
    heading: Vec3,
    /// Where it is from the car.
    offset: Vec3,
    /// Where the nose of the car pointed in the last frame, along the ground.
    nose: Vec3,
    /// How high an eye on the body is over the road.
    height: Option<f32>,
    /// The side of the car that it is on, for a view that has two: 1 the right, -1 the left.
    side: Option<f32>,
    /// The view that is chosen.
    view: View,
    /// The view that the last frame was drawn from. After a change it is the old one until
    /// the parts of the car are those of the new one.
    drawn: Option<View>,
    /// For how long the name of the view is still shown, in seconds.
    pub named: f32,
    /// It looks at the car from its right side.
    pub from_the_side: bool,
    /// It stands at a fixed eye.
    pub fixed: Option<Eye>,
    /// The look around the car.
    pub look: Look,
    /// Its boom.
    pub boom: Boom,
    /// How far it has risen over the nose, in the view from before the car.
    pub rise: Rise,
}
resource!(Chase);

impl Default for Chase {
    /// In the driver's seat.
    fn default() -> Self {
        Self {
            heading: Vec3::ZERO,
            offset: Vec3::ZERO,
            nose: Vec3::ZERO,
            height: None,
            side: None,
            view: View::Seat,
            drawn: None,
            named: 0.0,
            from_the_side: false,
            fixed: None,
            look: Look::default(),
            boom: Boom::default(),
            rise: Rise::default(),
        }
    }
}

/// The car as the camera sees it in a frame.
#[derive(Debug, Clone, Copy)]
pub struct Seen {
    /// The car.
    pub entity: Entity,
    /// Where it is in the picture, not where its last step left it.
    pub body: Pose,
    /// Its velocity, in m/s.
    pub velocity: Vec3,
    /// Its station on the road of the engine at its last step.
    pub station: Option<f64>,
    /// Whether the parts of the car that are on are those of the seat, where they follow
    /// the choice of the view a frame late.
    pub seat: Option<bool>,
}

/// The camera in a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    /// The view that it is.
    pub of: View,
    /// Where the camera is.
    pub place: Vec3,
    /// How it is turned.
    pub turned: Quat,
    /// Its angle of view from top to bottom, in degrees.
    pub view: f32,
    /// Whether it was elsewhere in the frame before, without a way between.
    pub is_cut: bool,
}

impl Chase {
    /// Forgets where the camera was: in the next frame it is where it belongs, at once.
    /// For when the car is put somewhere.
    pub fn seed(&mut self) {
        self.heading = Vec3::ZERO;
        self.nose = Vec3::ZERO;
        self.height = None;
        self.side = None;
        self.boom.forget();
        self.rise = Rise::default();
    }

    /// The view that is chosen.
    #[must_use]
    pub const fn view(&self) -> View {
        self.view
    }

    /// Whether the view from the driver's seat is chosen.
    #[must_use]
    pub fn from_the_seat(&self) -> bool {
        self.view == View::Seat
    }

    /// The view that is drawn, before the first frame the chosen one.
    #[must_use]
    pub fn drawn(&self) -> View {
        self.drawn.unwrap_or(self.view)
    }

    /// Chooses a view and leaves a fixed eye. The change is a cut.
    pub fn choose(&mut self, view: View) {
        self.view = view;
        self.named = NAMED;
        self.look = Look::default();
        if self.fixed.take().is_some() {
            self.seed();
        }
    }

    /// Stands at a fixed eye of the design.
    pub fn stand_at(&mut self, check: &Check) {
        self.see(Some(check.eye()), check.from_the_seat);
    }

    /// Stands at a fixed eye, or without one goes on. The parts of the car that are drawn are
    /// those that are seen from the seat, or those from outside.
    pub fn see(&mut self, eye: Option<Eye>, from_the_seat: bool) {
        self.fixed = eye;
        if self.from_the_seat() != from_the_seat {
            self.view = if from_the_seat {
                View::Seat
            } else {
                View::Near
            };
        }
    }

    /// The view of this frame. Where the parts of the car follow the choice a frame late,
    /// the eye waits for them: `seat` says whether they are those of the seat. A change of
    /// the view forgets where the camera was.
    fn now(&mut self, seat: Option<bool>) -> View {
        let is_ready = seat.is_none_or(|seat| seat == self.from_the_seat());
        let view = if is_ready { self.view } else { self.drawn() };
        if self.drawn.replace(view) != Some(view) {
            self.seed();
        }
        view
    }

    /// Where the camera is in this frame.
    pub fn shot(
        &mut self,
        car: &Seen,
        (course, solid): (&Course, &PhysicsWorld),
        seconds: f32,
    ) -> Shot {
        self.named = (self.named - seconds).max(0.0);
        let view = self.now(car.seat);
        let is_cut = self.heading == Vec3::ZERO;
        let (place, turned, angle) = match view.mount() {
            Mount::Rig(rig) => self.on_a_rig(rig, car, (course, solid), seconds),
            Mount::Body(eye) => {
                self.heading = Vec3::NEG_Z;
                let place = self.on_the_body(&eye, 1.0, car, course, seconds);
                (place, car.body.rotation * eye.turn(1.0), eye.view)
            }
            Mount::Beside(eye) => {
                self.heading = Vec3::NEG_Z;
                self.beside(&eye, car, (course, solid), seconds)
            }
        };
        Shot {
            of: view,
            place,
            turned,
            view: angle,
            is_cut,
        }
    }

    /// How the car goes in this frame, from where its nose pointed in the last one, with a
    /// boom that turns with it.
    fn going(&mut self, car: &Seen, seconds: f32) -> Going {
        let nose = level_nose(&car.body);
        let before = std::mem::replace(&mut self.nose, nose);
        let turned = before.cross(nose).y.clamp(-1.0, 1.0).asin();
        Going {
            velocity: car.velocity,
            turn: turned / seconds.max(1.0e-4),
            boom: LOOKS.map(|after| turned / seconds.max(1.0e-4) * after),
        }
    }

    /// The same with the boom of a rig, whose heading follows the `wanted` one in `time`
    /// seconds while that one turns on with the car.
    fn going_on_a_rig(&mut self, car: &Seen, wanted: Vec3, time: f32, seconds: f32) -> Going {
        let going = self.going(car, seconds);
        let (across, along) = (self.heading.cross(wanted).y, self.heading.dot(wanted));
        let behind = across.atan2(along);
        let boom = LOOKS.map(|after| {
            let part = part(time, after);
            behind * part + going.turn * (after - time * part)
        });
        Going { boom, ..going }
    }

    /// One frame at a rig, looking along where the car goes, nearly half towards where its
    /// nose points, and never nearer to something solid than its boom allows.
    fn on_a_rig(
        &mut self,
        rig: &Rig,
        car: &Seen,
        (course, solid): (&Course, &PhysicsWorld),
        seconds: f32,
    ) -> (Vec3, Quat, f32) {
        let body = &car.body;
        let nose = level_nose(body);
        let going = car.velocity.with_y(0.0);
        let fast = going.length();
        // A car that hardly goes forward has no direction but that of its nose.
        let is_going = ((going.dot(nose) - GOES.0) / (GOES.1 - GOES.0)).clamp(0.0, 1.0);
        let to_nose = 1.0 - (1.0 - TO_NOSE) * is_going;
        let going = going.normalize_or(nose);
        let wanted = (going * (1.0 - to_nose) + nose * to_nose).normalize_or(nose);
        let mut reach = rig.at(fast);
        let rises = car
            .station
            .map_or((0.0, 0.0), |station| rises(course, station, &reach));
        if self.heading == Vec3::ZERO && reach.aside != 0.0 {
            let ends = [1.0, -1.0].map(|side| {
                let aside = reach.aside * side;
                let end = Reach { aside, ..reach }.boom(nose, rises, &self.look).0;
                way(body, None, body.position + end)
            });
            self.side = Some(roomier(&ends, car, (course, solid)));
        }
        reach.aside *= self.side.unwrap_or(1.0);
        let parts = (part(rig.times.0, seconds), part(rig.times.1, seconds));
        let (place, aim) = self.behind(body, wanted, (&reach, rises), parts);
        if self.from_the_side {
            return (place, looking(place, aim, 0.0), reach.view);
        }
        let mut way = way(body, None, place);
        let going = self.going_on_a_rig(car, wanted, rig.times.1, seconds);
        let is_before = reach.back < 0.0;
        if is_before {
            way = self.rise.way((solid, car.entity), way, &going, seconds);
        }
        let place = way.end;
        let eye = self.boom.eye((solid, car.entity), way, going, seconds);
        if is_before {
            let left = 1.0 - self.boom.short / way.long();
            reach.view = self.rise.lens(reach.view, left);
        }
        // Nearer, the camera looks where it looked: close over the roof an aim at the car would
        // whirl the picture around.
        let aim = aim + (eye - place);
        let lean = (body.rotation * Vec3::X).y.clamp(-1.0, 1.0).asin() * LEAN;
        let lean = lean * reach.back.signum();
        (eye, looking(eye, aim, -lean), reach.view)
    }

    /// One frame at an eye that goes with the body beside it, on the side with more room.
    fn beside(
        &mut self,
        eye: &OnBody,
        car: &Seen,
        (course, solid): (&Course, &PhysicsWorld),
        seconds: f32,
    ) -> (Vec3, Quat, f32) {
        let around = car.body.rotation * Vec3::new(0.0, AROUND, eye.at.z);
        let corner = Some(car.body.position + around);
        let to = |side: f32| {
            let at = Vec3::new(eye.at.x * side, eye.at.y, eye.at.z);
            car.body.position + car.body.rotation * at
        };
        let side = self.side.unwrap_or_else(|| {
            let ends = [1.0, -1.0].map(|side| way(&car.body, corner, to(side)));
            roomier(&ends, car, (course, solid))
        });
        self.side = Some(side);
        let end = self.on_the_body(eye, side, car, course, seconds);
        let way = way(&car.body, corner, end);
        let going = self.going(car, seconds);
        let place = self.boom.eye((solid, car.entity), way, going, seconds);
        (place, car.body.rotation * eye.turn(side), eye.view)
    }

    /// One frame of a rig: where the camera is and what it looks at, on a free way. Its
    /// heading follows the `wanted` one, which is level. `rises` says how much higher the road is where
    /// the camera is and where it looks than under the car: the camera keeps its height
    /// over the road under it, on a hill too.
    fn behind(
        &mut self,
        car: &Pose,
        wanted: Vec3,
        (reach, rises): (&Reach, (f32, f32)),
        parts: (f32, f32),
    ) -> (Vec3, Vec3) {
        if self.heading == Vec3::ZERO {
            self.heading = wanted;
            self.offset = reach.boom(wanted, rises, &self.look).0;
        }
        self.heading = (self.heading + (wanted - self.heading) * parts.1).normalize_or(wanted);
        if self.from_the_side {
            let beside = self.heading.cross(Vec3::Y) * 6.5 + Vec3::Y * 1.2;
            return (car.position + beside, car.position + Vec3::Y * 0.6);
        }
        // The place follows from the car, so that a steady speed does not lengthen the
        // way to it.
        let (wanted, aim) = reach.boom(self.heading, rises, &self.look);
        self.offset += (wanted - self.offset) * parts.0;
        (car.position + self.offset, car.position + aim)
    }

    /// One frame of an eye on the body: where it is. It turns and leans with the body, and
    /// follows a shock up or down in its time.
    ///
    /// What follows late is the height of the eye over the road, not its height in the
    /// world: a body that climbs with the road keeps its height over it, so on a hill the
    /// eye stays at its point of the body. Late in the height of the world the eye of the
    /// driver stood under that point by what the road climbs in 0.03 s, 57 mm at 1.8 m/s.
    fn on_the_body(
        &mut self,
        eye: &OnBody,
        side: f32,
        car: &Seen,
        course: &Course,
        seconds: f32,
    ) -> Vec3 {
        let at = Vec3::new(eye.at.x * side, eye.at.y, eye.at.z);
        let place = car.body.position + car.body.rotation * at;
        if eye.shock <= 0.0 {
            return place;
        }
        let near = car.station.map(|station| (station, 20.0));
        let over = course.road.place_of(place.as_dvec3(), near).height as f32;
        let height = self.height.map_or(over, |height| {
            height + (over - height) * part(eye.shock, seconds)
        });
        self.height = Some(height);
        place + Vec3::Y * (height - over)
    }
}

/// Where the nose of a car points along the ground, of length one.
fn level_nose(body: &Pose) -> Vec3 {
    (body.rotation * Vec3::NEG_Z)
        .with_y(0.0)
        .normalize_or_zero()
}

/// The part of a way that something goes in a frame that follows in `time` seconds.
fn part(time: f32, seconds: f32) -> f32 {
    1.0 - (-seconds / time).exp()
}

/// The way of a boom from over a car.
fn way(body: &Pose, corner: Option<Vec3>, end: Vec3) -> Way {
    Way {
        hub: body.position + Vec3::Y * HUB,
        corner,
        end,
    }
}

/// The side with more room, of the ways to the right (1) and to the left (-1): the one whose
/// way is longer, and when both are free the one with more road beside the car.
fn roomier(ways: &[Way; 2], car: &Seen, (course, solid): (&Course, &PhysicsWorld)) -> f32 {
    let [right, left] = ways.map(|way| way.is_free(solid, car.entity));
    if (left - right).abs() > ROOM {
        return (right - left).signum();
    }
    let near = car.station.map(|station| (station, 20.0));
    let place = course.road.place_of(car.body.position.as_dvec3(), near);
    if place.right > 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// How much higher the road is than at a station, in metres: where the camera behind the
/// car is, and where it looks.
#[must_use]
pub fn rises(course: &Course, station: f64, reach: &Reach) -> (f32, f32) {
    let height = |along: f32| course.road.frame(station + f64::from(along)).centre.y;
    let here = height(0.0);
    (
        (height(-reach.back) - here) as f32,
        (height(reach.ahead) - here) as f32,
    )
}

/// Where the body of the car is in the picture, and how it is turned: between its two last
/// steps, as the engine draws it.
#[must_use]
pub fn drawn(poses: &StepPoses, fixed: &FixedTime, car: Entity, transform: &Transform) -> Pose {
    let drawn = poses.drawn(car, transform, fixed.interpolation());
    drawn.unwrap_or(Pose::of(transform))
}

/// Puts the camera where its view has it, or at a fixed eye.
pub fn follow(
    time: Res<Time>,
    mut chase: ResMut<Chase>,
    step: (Res<StepPoses>, Res<FixedTime>),
    (course, solid): (Res<Course>, Res<PhysicsWorld>),
    cars: Query<(Entity, &Car, &Transform, &Velocity)>,
    mut cameras: Query<(&mut Transform, &mut Camera), Without<Car>>,
    parts: OptionalRes<InView>,
) {
    let Some((mut transform, mut camera)) = cameras.iter_mut().next() else {
        return;
    };
    if let Some(eye) = chase.fixed {
        *camera = Camera::perspective(eye.view, 0.1, 4000.0);
        transform.position = eye.place;
        transform.rotation = looking(eye.place, eye.aim, eye.roll.to_radians());
        return;
    }
    let Some((entity, seen, body, velocity)) = cars.iter().next() else {
        return;
    };
    let car = Seen {
        entity,
        body: drawn(&step.0, &step.1, entity, body),
        velocity: velocity.linear,
        station: seen.station,
        seat: parts.get().map(|view| view.seat),
    };
    let shot = chase.shot(&car, (&course, &solid), time.delta_secs());
    *camera = Camera::perspective(shot.view, 0.1, 4000.0);
    transform.position = shot.place;
    transform.rotation = shot.turned;
}

#[cfg(test)]
mod tests;
