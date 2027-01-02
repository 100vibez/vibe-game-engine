//! The camera of the turntable: it goes round a point of the car, near or far, and never
//! into the car or under the ground.

use std::f32::consts::{PI, TAU};

use copper_cut::chase;
use vibe_engine::prelude::*;

use super::solid::Solid;

/// The angle of view from the lower to the upper edge of the picture, in degrees: that of a
/// long lens, which does not bend the lines of the body.
pub const VIEW: f32 = 30.0;
/// The nearest and the farthest that the eye is from the point that it looks at, in metres:
/// from there eight cars beside each other are in the picture.
const REACH: (f32, f32) = (0.10, 32.0);
/// From so far away the middle of the car is the middle of the picture again.
const MIDDLE_AT: f32 = 14.0;
/// The lowest and the highest corner of a car by which a picture has room for it, but for
/// how wide it is.
const ROOM: (Vec3, Vec3) = (Vec3::new(0.0, 0.0, -2.1), Vec3::new(0.0, 1.25, 2.45));
/// The part of the picture that cars beside each other fill at the most.
const FILLS: f32 = 0.94;
/// How far the eye stays out of every surface, and over the ground.
const CLEAR: f32 = 0.05;
/// How far the point that is looked at goes from the middle, sideways and along.
const ASIDE: (f32, f32) = (11.0, 4.5);
/// How far it is over the ground.
const HIGH: (f32, f32) = (0.02, 1.6);
/// The steepest that the eye looks down.
const STEEP: f32 = 1.55;
/// The part of the way to where the hand has it that the picture goes in a second, as the
/// rate of an exponential.
const EASE: f32 = 14.0;

/// Where the eye is, from the point that it looks at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    /// The point that is looked at, from the ground under the middle of the car: to its left,
    /// up and towards its nose.
    pub aim: Vec3,
    /// How far the eye is round the car, in radians: 0 before the nose, a quarter at its left.
    pub round: f32,
    /// How steeply the eye looks down, in radians.
    pub over: f32,
    /// How far the eye is from the point, in metres.
    pub far: f32,
}

impl Orbit {
    /// A view from its angles in degrees.
    pub const fn new(aim: Vec3, round: f32, over: f32, far: f32) -> Self {
        let degree = PI / 180.0;
        let (round, over) = (round * degree, over * degree);
        Self {
            aim,
            round,
            over,
            far,
        }
    }

    /// The way from the point to the eye.
    fn out(&self) -> Vec3 {
        let (sin, cos) = self.round.sin_cos();
        Vec3::new(
            sin * self.over.cos(),
            self.over.sin(),
            cos * self.over.cos(),
        )
    }

    /// The place of the eye.
    pub fn eye(&self) -> Vec3 {
        self.aim + self.out() * self.far
    }

    /// The place of the camera and how it is turned.
    pub fn place(&self) -> Transform {
        let (eye, out) = (self.eye(), self.out());
        Transform::from_position(eye).with_rotation(chase::looking(eye, eye - out, 0.0))
    }

    /// The lens: what is nearer than a part of the distance is not drawn, so that a wheel nut
    /// and the whole car both have their depth told apart.
    pub fn lens(&self) -> Camera {
        Camera::perspective(VIEW, (self.far * 0.1).clamp(0.01, 0.2), 1500.0)
    }

    /// Turns round the car by pixels of a drag in a picture so many pixels high. The car
    /// follows the hand.
    pub fn turn(&mut self, drag: Vec2, height: f32) {
        let height = height.max(1.0);
        self.round -= drag.x / height * PI;
        self.over = (self.over + drag.y / height * PI).min(STEEP);
    }

    /// Moves the point that is looked at by pixels of a drag. What is at that point stays
    /// under the hand.
    pub fn shift(&mut self, drag: Vec2, height: f32) {
        let pixel = 2.0 * self.far * (VIEW.to_radians() * 0.5).tan() / height.max(1.0);
        let turned = self.place().rotation;
        self.aim += (turned * Vec3::NEG_X * drag.x + turned * Vec3::Y * drag.y) * pixel;
    }

    /// Goes nearer to what is under the pointer, or farther from it: the distance is
    /// multiplied by `factor`. The pointer stays over the same place, and the car is turned
    /// about what is looked at there from then on. Going away brings the middle of the car
    /// back to the middle of the picture.
    pub fn zoom(&mut self, factor: f32, at: Option<Vec3>, home: Vec3) {
        let out = self.out();
        let was = self.far;
        let (near, deep) = at.map_or((self.aim, was), |at| (at, (self.eye() - at).dot(out)));
        if deep <= 0.0 {
            return;
        }
        // The same factor for everything, so that the picture only grows about the pointer.
        let far = (deep * factor).clamp(REACH.0, REACH.1.max(deep));
        let eye = near + (self.eye() - near) * (far / deep);
        self.far = far.min(REACH.1);
        self.aim = eye - out * far;
        if factor > 1.0 {
            let left = (MIDDLE_AT - self.far) / (MIDDLE_AT - was.min(MIDDLE_AT - 1e-3));
            self.aim = home.lerp(self.aim, left.clamp(0.0, 1.0));
        }
    }

    /// The same view from so far away that a row of cars is in the picture, which reaches
    /// `half` metres to each side and whose picture is `aspect` times as wide as it is high.
    pub fn with_room_for(mut self, half: f32, aspect: f32) -> Self {
        let turned = self.place().rotation;
        let high = (VIEW.to_radians() * 0.5).tan() * FILLS;
        let (low, top) = ROOM;
        let mut far = REACH.0;
        let side = Vec3::X * half;
        for corner in corners(low - side, top + side) {
            let at = turned.inverse() * (corner - self.aim);
            let needs = (at.x.abs() / (high * aspect)).max(at.y.abs() / high);
            far = far.max(at.z + needs);
        }
        self.far = far;
        self
    }

    /// Keeps the eye over the ground and out of the car, and the point near the car.
    pub fn keep(&mut self, solid: &Solid) {
        let side = Vec3::new(ASIDE.0, 0.0, ASIDE.1);
        self.aim = self
            .aim
            .clamp(-side + Vec3::Y * HIGH.0, side + Vec3::Y * HIGH.1);
        self.far = self.far.clamp(REACH.0, REACH.1);
        self.over_the_ground();
        // Seen from far outside, the outermost surface on the way in is where the eye stops.
        let out = self.out();
        let start = self.aim + out * (REACH.1 + 6.0);
        if let Some(first) = solid.hit(start, -out) {
            let surface = REACH.1 + 6.0 - first;
            self.far = self.far.max(surface + CLEAR).min(REACH.1);
            self.over_the_ground();
        }
    }

    fn over_the_ground(&mut self) {
        let lowest = ((CLEAR - self.aim.y) / self.far).clamp(-1.0, 1.0).asin();
        self.over = self.over.clamp(lowest, STEEP);
    }

    /// The view after `seconds` on the way to another one.
    pub fn eased(&self, to: &Self, seconds: f32) -> Self {
        let part = 1.0 - (-EASE * seconds).exp();
        let between = |from: f32, to: f32| from + (to - from) * part;
        Self {
            aim: self.aim.lerp(to.aim, part),
            round: between(self.round, to.round),
            over: between(self.over, to.over),
            // Even in parts of the distance is even to the eye.
            far: between(self.far.ln(), to.far.ln()).exp(),
        }
    }

    /// The same view with the turns round the car taken off that bring it farther than half a
    /// turn from another one, so that the way there is the short one.
    pub fn nearest_to(mut self, other: &Self) -> Self {
        let turns = ((other.round - self.round) / TAU).round();
        self.round += turns * TAU;
        self
    }
}

/// The eight corners of a box.
fn corners(low: Vec3, top: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|number| {
        let side = |bit: usize, low: f32, top: f32| if number & bit == 0 { low } else { top };
        Vec3::new(
            side(1, low.x, top.x),
            side(2, low.y, top.y),
            side(4, low.z, top.z),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Vec3 = Vec3::new(0.0, 0.55, 0.2);

    fn start() -> Orbit {
        Orbit::new(HOME, 40.0, 10.0, 7.0)
    }

    /// A box as large as the car.
    fn car() -> Solid {
        Solid::cuboid(Vec3::new(-1.0, 0.1, -2.0), Vec3::new(1.0, 1.2, 2.4))
    }

    /// Where a point is in the picture, from -1 to 1 up and to the right.
    fn seen(orbit: &Orbit, point: Vec3) -> Vec2 {
        let place = orbit.place();
        let from = place.rotation.inverse() * (point - place.position);
        Vec2::new(from.x, from.y) / -from.z
    }

    #[test]
    fn the_eye_goes_all_round_from_the_ground_to_above() {
        let front = Orbit::new(HOME, 0.0, 0.0, 7.0);
        assert!((front.eye() - (HOME + Vec3::Z * 7.0)).length() < 1e-4);
        let left = Orbit::new(HOME, 90.0, 0.0, 7.0);
        assert!((left.eye() - (HOME + Vec3::X * 7.0)).length() < 1e-4);
        let mut low = start();
        low.turn(Vec2::new(0.0, -5000.0), 900.0);
        low.keep(&car());
        assert!((low.eye().y - CLEAR).abs() < 1e-3, "{}", low.eye());
        let mut high = start();
        high.turn(Vec2::new(0.0, 5000.0), 900.0);
        high.keep(&car());
        assert!(high.over > 1.5);
    }

    #[test]
    fn the_car_follows_the_hand() {
        // The corner of the car that is nearest to the eye.
        let corner = Vec3::new(0.9, 0.5, 2.0);
        let before = start();
        let mut turned = before;
        turned.turn(Vec2::new(40.0, 0.0), 900.0);
        assert!(seen(&turned, corner).x > seen(&before, corner).x);
        let mut shifted = before;
        shifted.shift(Vec2::new(40.0, 25.0), 900.0);
        // A picture of 900 pixels is as high as twice the tangent of half the view.
        let pixel = 2.0 * (VIEW.to_radians() * 0.5).tan() / 900.0;
        let moved = seen(&shifted, HOME) - seen(&before, HOME);
        assert!((moved - Vec2::new(40.0, -25.0) * pixel).length() < 1e-4);
    }

    #[test]
    fn what_is_under_the_pointer_stays_there_while_the_eye_goes_near() {
        let nut = Vec3::new(0.98, 0.45, 1.35);
        let mut near = start();
        let before = seen(&near, nut);
        for _ in 0..20 {
            near.zoom(0.85, Some(nut), HOME);
            assert!((seen(&near, nut) - before).length() < 1e-3);
        }
        assert!((near.eye() - nut).length() < 0.4, "{}", near.eye());
        // And what is turned about from then on is as deep as the nut.
        let deep = (near.eye() - nut).dot(near.out());
        assert!((near.far - deep).abs() < 1e-3);
    }

    #[test]
    fn going_away_brings_the_whole_car_back_to_the_middle() {
        let mut view = Orbit::new(Vec3::new(0.9, 0.4, -1.8), 120.0, 5.0, 0.3);
        for _ in 0..60 {
            view.zoom(1.15, None, HOME);
            view.keep(&car());
        }
        assert!((view.far - REACH.1).abs() < 1e-3);
        assert!((view.aim - HOME).length() < 0.02, "{}", view.aim);
    }

    #[test]
    fn a_row_of_cars_is_in_the_picture_from_every_side() {
        let high = (VIEW.to_radians() * 0.5).tan();
        for cars in 2..=8 {
            let half = crate::stage::half_of_the_row(cars);
            for (aspect, round) in [1.6, 16.0 / 9.0]
                .into_iter()
                .flat_map(|aspect| (0..24).map(move |step| (aspect, step as f32 * 15.0)))
            {
                let view = Orbit::new(HOME, round, 12.0, 1.0).with_room_for(half, aspect);
                assert!(view.far < REACH.1, "{cars} cars from {} m", view.far);
                let row = corners(Vec3::new(-half, 0.0, -2.0), Vec3::new(half, 1.2, 2.4));
                let most = row.map(|corner| seen(&view, corner).abs());
                let most = most.into_iter().fold(Vec2::ZERO, Vec2::max);
                let is_in = most.x < high * aspect && most.y < high;
                assert!(is_in, "{cars} cars at {round} degrees: {most}");
            }
        }
    }

    #[test]
    fn the_eye_never_gets_into_the_car() {
        let car = car();
        for step in 0..720 {
            // About a point on the left side, all round: on the far side the whole car is
            // between.
            let mut view = Orbit::new(Vec3::new(1.0, 0.5, 0.0), step as f32 * 0.5, 8.0, 0.2);
            view.keep(&car);
            let eye = view.eye();
            let inside =
                eye.x.abs() < 1.0 && (0.1..1.2).contains(&eye.y) && (-2.0..2.4).contains(&eye.z);
            assert!(!inside, "{eye} at {step}");
        }
    }

    #[test]
    fn the_picture_follows_the_hand_within_a_moment_and_by_the_short_way() {
        let to = Orbit::new(HOME, 400.0, 20.0, 2.0);
        let from = start();
        let to = to.nearest_to(&from);
        assert!((to.round - 40f32.to_radians()).abs() < 1e-4);
        let mut now = from;
        for _ in 0..30 {
            now = now.eased(&to, 1.0 / 60.0);
        }
        assert!((now.far - 2.0).abs() < 0.01 && (now.over - to.over).abs() < 0.001);
    }
}
