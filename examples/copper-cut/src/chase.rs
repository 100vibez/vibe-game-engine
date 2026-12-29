//! The cameras: in the driver's seat, behind the car, and at the fixed eyes of the design.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use glam::{DVec3, Mat3};
use vibe_engine::core::{Pose, StepPoses};
use vibe_engine::ecs::{Entity, OptionalRes, Query, Res, ResMut, Without};
use vibe_engine::physics::{PhysicsWorld, Velocity};
use vibe_engine::prelude::*;

use crate::boom::{Boom, Look, Reach, DRIVE, FAR, TIMES};
use crate::game::Car;
use crate::road::{to_world, Course};
use crate::shown::InView;

/// How much of the way from where the car goes to where its nose points the camera looks.
const TO_NOSE: f32 = 0.45;
/// How much of the lean of the car the camera takes.
const LEAN: f32 = 0.25;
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

/// An eye that stands still.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    /// Where it is, and what it looks at.
    pub place: Vec3,
    /// What it looks at.
    pub aim: Vec3,
    /// Its angle of view from top to bottom, in degrees.
    pub view: f32,
    /// How far its picture is turned with the clock, in degrees.
    pub roll: f32,
}

/// A fixed eye of the design: a picture that every build is compared by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Check {
    /// Its letter on the sheets.
    pub name: &'static str,
    /// The station of the survey at which the car stands.
    pub station: f64,
    /// The eye and what it looks at, as the survey has them.
    pub eye: [f64; 3],
    /// What it looks at.
    pub aim: [f64; 3],
    /// Its angle of view from top to bottom, and how far its picture is turned with the
    /// clock, in degrees.
    pub view: (f32, f32),
    /// Whether it is the eye of the driver: the car is drawn as from the seat.
    pub from_the_seat: bool,
}

/// The three fixed eyes of the first drive: A behind the car at 40 m, C beside the grate
/// at 118.93 m, and B in the seat at 304 m.
///
/// A is the eye of the painting of the design, which rules for this picture: about 7 m
/// from the car and half a metre to the right of its lane, so that the whole car is in
/// the middle of the picture, over the lower edge. The camera that follows the car while
/// it drives is nearer, at its own numbers.
pub const CHECKS: [Check; 3] = [
    Check {
        name: "A",
        station: 40.0,
        eye: [3.500, 3.880, 33.850],
        aim: [-1.000, 3.580, 57.750],
        view: (43.0, 0.0),
        from_the_seat: false,
    },
    Check {
        name: "C",
        station: 118.93,
        eye: [-24.860, 9.013, 111.701],
        aim: [-30.018, 8.271, 111.529],
        view: (37.0, 7.0),
        from_the_seat: false,
    },
    Check {
        name: "B",
        station: 304.0,
        eye: [-98.198, 22.048, 268.137],
        aim: [-83.100, 18.825, 293.860],
        view: (58.0, 0.0),
        from_the_seat: true,
    },
];

impl Check {
    /// The eye in the world of the engine.
    #[must_use]
    pub fn eye(&self) -> Eye {
        let point = |point: [f64; 3]| to_world(DVec3::from(point)).as_vec3();
        Eye {
            place: point(self.eye),
            aim: point(self.aim),
            view: self.view.0,
            roll: self.view.1,
        }
    }
}

/// What the camera keeps from frame to frame.
#[derive(Debug, Clone, Copy)]
pub struct Chase {
    /// Where it looks along the ground, of length one. Zero before the first frame.
    heading: Vec3,
    /// Where it is from the car.
    offset: Vec3,
    /// How high the eye of the driver is over the road.
    height: Option<f32>,
    /// It looks from the driver's seat, not from behind the car.
    pub from_the_seat: bool,
    /// Whether it was in the seat in the last frame.
    was_in_the_seat: Option<bool>,
    /// It looks at the car from its right side.
    pub from_the_side: bool,
    /// It stands at a fixed eye.
    pub fixed: Option<Eye>,
    /// Behind the car it is at the far rig, not at that of the drive.
    pub far: bool,
    /// The look around the car.
    pub look: Look,
    /// Its boom behind the car.
    pub boom: Boom,
}
resource!(Chase);

impl Default for Chase {
    /// In the driver's seat.
    fn default() -> Self {
        Self {
            heading: Vec3::ZERO,
            offset: Vec3::ZERO,
            height: None,
            from_the_seat: true,
            was_in_the_seat: None,
            from_the_side: false,
            fixed: None,
            far: false,
            look: Look::default(),
            boom: Boom::default(),
        }
    }
}

impl Chase {
    /// Forgets where the camera was: in the next frame it is where it belongs, at once.
    /// For when the car is put somewhere.
    pub fn seed(&mut self) {
        self.heading = Vec3::ZERO;
        self.height = None;
        self.boom.forget();
    }

    /// Whether the eye is in the seat in this frame. Where the parts of the car follow the
    /// choice a frame late, it goes with them: `parts` says whether they are those of the
    /// seat. A change of the view forgets where the camera was.
    fn in_the_seat(&mut self, parts: Option<bool>) -> bool {
        let seat = parts.unwrap_or(self.from_the_seat);
        if self.was_in_the_seat.replace(seat) != Some(seat) {
            self.seed();
        }
        seat
    }

    /// One frame behind the car: where the camera is and what it looks at, on a free
    /// way. `nose` and `going` are level. `rises` says how much higher the road is where
    /// the camera is and where it looks than under the car: the camera keeps its height
    /// over the road under it, on a hill too.
    fn behind(
        &mut self,
        car: &Pose,
        (nose, going): (Vec3, Vec3),
        (reach, rises): (&Reach, (f32, f32)),
        parts: (f32, f32),
    ) -> (Vec3, Vec3) {
        let wanted = (going * (1.0 - TO_NOSE) + nose * TO_NOSE).normalize_or(nose);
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

    /// The rig behind the car at a speed in m/s.
    #[must_use]
    pub fn reach(&self, speed: f32) -> Reach {
        if self.far { FAR } else { DRIVE }.at(speed)
    }

    /// One frame in the seat: where the eye is. It turns and leans with the body, and
    /// follows a shock up or down in 0.04 s.
    ///
    /// What follows late is the height of the eye over the road, not its height in the
    /// world: a body that climbs with the road keeps its height over it, so on a hill the
    /// eye stays at its point of the body. Late in the height of the world it stood under
    /// that point by what the road climbs in 0.03 s, 57 mm at 1.8 m/s. `near` is the
    /// station of the car at its last step.
    fn seat(&mut self, car: &Pose, course: &Course, near: Option<f64>, part: f32) -> Vec3 {
        let eye = car.position + car.rotation * SEAT.0;
        let near = near.map(|station| (station, 20.0));
        let over = course.road.place_of(eye.as_dvec3(), near).height as f32;
        let height = self
            .height
            .map_or(over, |height| height + (over - height) * part);
        self.height = Some(height);
        eye + Vec3::Y * (height - over)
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

/// Where a car is put for a fixed eye of the design.
///
/// For the eye of the driver the car is moved along the ground until its seat is at the
/// eye: the sheet has the eye over the road with level axes, which on a hill is a hand
/// from where the seat of a car is that stands there.
#[must_use]
pub fn stands(check: &Check) -> Transform {
    let mut car = crate::road::recovery(check.station);
    if check.from_the_seat {
        let moved = check.eye().place - (car.position + car.rotation * SEAT.0);
        car.position += Vec3::new(moved.x, 0.0, moved.z);
    }
    car
}

/// Where the body of the car is in the picture, and how it is turned: between its two last
/// steps, as the engine draws it.
#[must_use]
pub fn drawn(poses: &StepPoses, fixed: &FixedTime, car: Entity, transform: &Transform) -> Pose {
    let drawn = poses.drawn(car, transform, fixed.interpolation());
    drawn.unwrap_or(Pose::of(transform))
}

/// How a camera is turned that looks from a place at a point, its picture turned with the
/// clock by `roll` radians.
#[must_use]
pub fn looking(place: Vec3, aim: Vec3, roll: f32) -> Quat {
    let forward = (aim - place).normalize_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let axes = Mat3::from_cols(right, right.cross(forward), -forward);
    Quat::from_mat3(&axes) * Quat::from_rotation_z(roll)
}

/// Puts the camera where the driver sits, or behind the car at its rig ([`DRIVE`]), looking
/// along where the car goes, nearly half towards where its nose points, and never nearer
/// to something solid than its boom allows. Or at a fixed eye.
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
    // Where the car is in the picture, not where its last step left it.
    let car = drawn(&step.0, &step.1, entity, body);
    let level = |vector: Vec3| Vec3::new(vector.x, 0.0, vector.z);
    let nose = level(car.rotation * Vec3::NEG_Z).normalize_or_zero();
    let going = level(velocity.linear);
    let fast = going.length();
    let is_going = fast > 1.0 && going.dot(nose) > 0.0;
    let going = if is_going { going / fast } else { nose };
    let part = |seconds: f32| 1.0 - (-time.delta_secs() / seconds).exp();
    let reach = chase.reach(fast);
    let rises = seen
        .station
        .map_or((0.0, 0.0), |station| rises(&course, station, &reach));
    let in_the_seat = chase.in_the_seat(parts.get().map(|view| view.seat));
    let parts = (part(TIMES.0), part(TIMES.1));
    let (place, aim) = chase.behind(&car, (nose, going), (&reach, rises), parts);
    if in_the_seat {
        chase.boom.forget();
        *camera = Camera::perspective(SEAT.1, 0.1, 4000.0);
        transform.position = chase.seat(&car, &course, seen.station, part(SEAT.2));
        transform.rotation = car.rotation * Quat::from_rotation_x(-SEAT_DOWN.to_radians());
        return;
    }
    chase.height = None;
    *camera = Camera::perspective(reach.view, 0.1, 4000.0);
    let lean = (car.rotation * Vec3::X).y.clamp(-1.0, 1.0).asin() * LEAN;
    // The boom shortens before a wall, and the camera looks where it looked.
    let free = (car.position, place);
    let eye = chase.boom.eye(&solid, entity, free, time.delta_secs());
    transform.position = eye;
    transform.rotation = looking(eye, aim + (eye - place), -lean);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::road;

    #[test]
    fn the_eye_waits_for_the_parts_of_the_car() {
        let mut chase = Chase {
            from_the_seat: false,
            ..Chase::default()
        };
        // A car without models has no parts to wait for.
        assert!(!chase.in_the_seat(None));
        // The parts of the seat are still on: the eye stays there for that frame.
        chase.heading = Vec3::X;
        assert!(chase.in_the_seat(Some(true)));
        assert_eq!(chase.heading, Vec3::ZERO, "a change forgets where it was");
        chase.heading = Vec3::X;
        assert!(chase.in_the_seat(Some(true)));
        assert_eq!(chase.heading, Vec3::X, "and no change keeps it");
        assert!(!chase.in_the_seat(Some(false)));
    }

    /// A body that rides `over` metres over the road at a station, its nose along the road
    /// and its floor along the surface.
    fn riding(course: &Course, station: f64, over: f64) -> Pose {
        let frame = course.road.frame(station);
        let axes = Mat3::from_cols(
            frame.right.as_vec3(),
            frame.up.as_vec3(),
            -frame.forward.as_vec3(),
        );
        Pose {
            position: (frame.centre + frame.up * over).as_vec3(),
            rotation: Quat::from_mat3(&axes),
        }
    }

    #[test]
    fn the_eye_of_the_seat_stays_at_its_point_of_the_body_on_the_climb() {
        let course = Course::first_drive();
        let part = 1.0 - (-1.0_f32 / 60.0 / SEAT.2).exp();
        let mut chase = Chase::default();
        let (mut worst, mut climbed) = (0.0_f32, 0.0_f32);
        // 25 m/s at 60 frames a second, from 30 m to 400 m of the road.
        let mut before = None;
        for frame in 0..888 {
            let station = 30.0 + f64::from(frame) * 25.0 / 60.0;
            let car = riding(&course, station, 0.3);
            let point = car.position + car.rotation * SEAT.0;
            let eye = chase.seat(&car, &course, Some(station), part);
            worst = worst.max((eye - point).length());
            climbed = climbed.max(before.map_or(0.0, |y: f32| (point.y - y).abs()));
            before = Some(point.y);
        }
        assert!(
            climbed * 60.0 > 1.0,
            "the road climbs: {climbed} m in a frame"
        );
        assert!(worst < 0.001, "the eye is {worst} m from its point");
    }

    #[test]
    fn the_eye_of_the_seat_follows_a_shock_in_its_time() {
        let course = Course::first_drive();
        let part = 1.0 - (-1.0_f32 / 60.0 / SEAT.2).exp();
        let mut chase = Chase::default();
        let low = riding(&course, 100.0, 0.3);
        let high = riding(&course, 100.0, 0.33);
        let under = |eye: Vec3| (high.position + high.rotation * SEAT.0 - eye).length();
        chase.seat(&low, &course, Some(100.0), part);
        // The body is 30 mm higher at once: the eye is a third of the way after a frame,
        // and there to a millimetre after 0.15 s.
        let first = under(chase.seat(&high, &course, Some(100.0), part));
        assert!(
            (0.018..0.022).contains(&first),
            "{first} m under after a frame"
        );
        let mut last = first;
        for _ in 0..8 {
            last = under(chase.seat(&high, &course, Some(100.0), part));
        }
        assert!(last < 0.001, "{last} m under after 0.15 s");
    }

    #[test]
    fn the_eye_of_check_b_is_over_the_right_lane_at_304_m_with_level_axes() {
        // The sheet of the driver gives the eye at 304 m in the survey. It is the seat
        // over the place where a car is put, taken with level axes: 0.36 m to the left,
        // 1.02 m up and 0.18 m back. A car that stands on that hill leans with it, and
        // its seat is 15 cm from there.
        let car = road::recovery(304.0);
        let on_road = car.position - car.up() * 0.08;
        let level = |vector: Vec3| Vec3::new(vector.x, 0.0, vector.z).normalize();
        let (right, forward) = (level(car.right()), level(car.forward()));
        let eye = on_road + right * SEAT.0.x + Vec3::Y * SEAT.0.y - forward * SEAT.0.z;
        let check = CHECKS[2].eye();
        assert!(
            eye.distance(check.place) < 0.012,
            "{eye} against {}",
            check.place
        );
        let seat = car.position + car.rotation * SEAT.0;
        assert!((seat.distance(check.place) - 0.18).abs() < 0.03);
        // For the picture the car is moved until its seat is under the eye.
        let moved = stands(&CHECKS[2]);
        let seat = moved.position + moved.rotation * SEAT.0;
        let off = seat - check.place;
        assert!(off.x.abs() < 1.0e-4 && off.z.abs() < 1.0e-4 && off.y.abs() < 0.08);
        // It looks along the road, to the right of the nose and down: the valley.
        let looks = looking(check.place, check.aim, 0.0) * Vec3::NEG_Z;
        assert!(looks.dot(car.forward()) > 0.9 && looks.dot(car.right()) > 0.0);
        assert!(looks.y < 0.0);
    }

    /// Where a direction from the eye falls in its picture, as parts of its width from
    /// the left and of its height from the top. The picture is that of the sheets, 1256
    /// wide and 680 high.
    fn in_picture(eye: &Eye, towards: Vec3) -> (f32, f32) {
        let seen = looking(eye.place, eye.aim, 0.0).inverse() * towards;
        let reach = (eye.view.to_radians() / 2.0).tan();
        let (aside, up) = (seen.x / -seen.z / reach, seen.y / -seen.z / reach);
        (0.5 + aside * 680.0 / 1256.0 / 2.0, 0.5 - up / 2.0)
    }

    #[test]
    fn check_a_has_the_whole_car_in_the_middle_and_the_sun_at_the_upper_left() {
        let eye = CHECKS[0].eye();
        // The sun of the look at 357.5 from the left and 69.1 from the top of 1256 x 680.
        let (across, down) = in_picture(&eye, crate::look::towards_sun());
        assert!((across * 1256.0 - 357.5).abs() < 1.0, "{}", across * 1256.0);
        assert!((down * 680.0 - 69.1).abs() < 1.0, "{}", down * 680.0);
        // The car stands where a car is put at 40 m. The box around its body is whole in
        // the picture: in the middle of the width, nearly two fifths of it wide, with its
        // roof at the middle of the height and the road under its tail over the lower edge.
        let car = stands(&CHECKS[0]);
        let (wide, high, long, _) = crate::car::BODY;
        let on_road = car.position - car.up() * 0.08 + car.forward() * crate::car::overhang();
        let (mut across, mut down) = ((1.0_f32, 0.0_f32), (1.0_f32, 0.0_f32));
        for corner in 0..8 {
            let side = |bit: i32| if corner >> bit & 1 == 0 { -0.5 } else { 0.5 };
            let from_eye = on_road - eye.place
                + car.right() * wide * side(0)
                + car.up() * high * (side(1) + 0.5)
                + car.forward() * long * side(2);
            let (x, y) = in_picture(&eye, from_eye);
            across = (across.0.min(x), across.1.max(x));
            down = (down.0.min(y), down.1.max(y));
        }
        let middle = f32::midpoint(across.0, across.1);
        assert!((middle - 0.5).abs() < 0.02, "{middle} of the width");
        assert!((0.34..0.40).contains(&(across.1 - across.0)), "{across:?}");
        assert!((0.47..0.55).contains(&down.0) && down.1 < 1.0, "{down:?}");
    }

    #[test]
    fn a_picture_turned_with_the_clock_has_its_camera_turned_against_it() {
        let turned = looking(Vec3::ZERO, Vec3::NEG_Z, 7.0_f32.to_radians());
        // The top of the camera leans to its left, so what stands upright leans right.
        assert!((turned * Vec3::Y).x < -0.1);
    }
}
