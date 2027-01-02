//! The fixed eyes of the design: pictures that every build is compared by. The stills tool
//! draws them.

use std::sync::OnceLock;

use glam::{DVec3, Mat3};
use vibe_engine::prelude::*;

use crate::chase::SEAT;
use crate::look::knob;
use crate::road::to_world;

/// What is nearer to a camera outside of the car than this is cut away, in metres.
const NEAREST: f32 = 0.1;
/// The same for the driver, whose eye has the lining of the roof beside it: at 80 mm its roll
/// was still cut open. Every step nearer makes the depth of what is far away coarser, so it
/// is no nearer than it has to be.
/// `COPPER_LOOK_SEAT_NEAREST` replaces it while it is tuned.
const SEAT_NEAREST: f32 = 0.05;
/// How far a camera sees, in metres.
const FARTHEST: f32 = 4000.0;

/// The camera with the angle `view` from top to bottom, in degrees, from the seat or not.
#[must_use]
pub fn lens(view: f32, from_the_seat: bool) -> Camera {
    static SEATED: OnceLock<f32> = OnceLock::new();
    let nearest = if from_the_seat {
        *SEATED.get_or_init(|| knob("SEAT_NEAREST", SEAT_NEAREST))
    } else {
        NEAREST
    };
    Camera::perspective(view, nearest, FARTHEST)
}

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

/// How a camera is turned that looks from a place at a point, its picture turned with the
/// clock by `roll` radians.
#[must_use]
pub fn looking(place: Vec3, aim: Vec3, roll: f32) -> Quat {
    let forward = (aim - place).normalize_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let axes = Mat3::from_cols(right, right.cross(forward), -forward);
    Quat::from_mat3(&axes) * Quat::from_rotation_z(roll)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::road;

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
    fn the_driver_sees_the_lining_of_the_roof_and_a_camera_outside_keeps_its_depth() {
        let near = |from_the_seat| match lens(50.0, from_the_seat).projection {
            Projection::Perspective { near, .. } => near,
            Projection::Orthographic { .. } => panic!("no perspective"),
        };
        assert!(near(true) < 0.08, "the lining is cut at {} m", near(true));
        assert!((near(false) - 0.1).abs() < 1.0e-6);
    }

    #[test]
    fn a_picture_turned_with_the_clock_has_its_camera_turned_against_it() {
        let turned = looking(Vec3::ZERO, Vec3::NEG_Z, 7.0_f32.to_radians());
        // The top of the camera leans to its left, so what stands upright leans right.
        assert!((turned * Vec3::Y).x < -0.1);
    }
}
