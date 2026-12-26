//! Casts that nearly go along the surface that they meet, 80° to 89.9° from its normal
//! (REQ-PHYS-018, criteria 7 and 8), and slides inside the skin over the seams of a mesh.
//!
//! The search stops within a tolerance of a surface, measured across it. Along the way that is
//! the tolerance divided by the sine of the angle between the way and the surface, so such a
//! cast ends early by more. Late it ends only by the rounding of the points of the collider in
//! `f32`, divided by the same sine.

use super::seams::squares;
use super::truth::meets_round;
use super::uncut::{colliders, Collider};
use super::*;
use crate::rapier::parry::shape::Cone;

/// From the normal, in degrees.
const ANGLES: [f32; 5] = [80.0, 88.0, 89.0, 89.5, 89.9];

/// What a set of casts showed: how much too early and too late they ended at most, times the
/// sine of the angle to the surface, in metres, and how far a normal was off, in degrees.
#[derive(Default, Debug)]
struct Across {
    early: f64,
    late: f64,
    normal: f32,
    casts: usize,
}

impl Across {
    fn add(&mut self, truth: f64, hit: &ShapeCastHit, (normal, to): (Vec3, Vec3)) {
        let sine = -f64::from(to.dot(normal));
        let early = (truth - f64::from(hit.time_of_impact)) * sine;
        self.early = self.early.max(early);
        self.late = self.late.max(-early);
        let off = hit.normal1.angle_between(normal).to_degrees();
        self.normal = self.normal.max(off);
        self.casts += 1;
    }

    /// `half` is how far the collider reaches, and `round` its size when it has a round side.
    fn check(&self, case: &str, half: f32, round: f32) {
        println!("{case}: {self:?}");
        let step = f64::from(half * f32::EPSILON);
        let tolerance = 0.000_003 + 4.0 * f64::from(round * f32::EPSILON) + step;
        assert!(self.casts > 50, "{case}: {self:?}");
        assert!(self.early < tolerance, "{case}: {self:?}");
        assert!(self.late < 0.000_002 + step, "{case}: {self:?}");
        // What is kept apart here, 2 cm or more, does not grow with the tolerance.
        let lean = match round {
            500.0.. => 5.0,
            50.0.. => 2.0,
            _ => 1.0,
        };
        assert!(self.normal < lean, "{case}: {self:?}");
    }
}

/// A way at an angle from the normal, to one side.
fn way(normal: Vec3, aside: Vec3, angle: f32) -> Vec3 {
    let (sin, cos) = angle.to_radians().sin_cos();
    let aside = (aside - normal * aside.dot(normal)).normalize();
    (aside * sin - normal * cos).normalize()
}

#[test]
fn req_phys_018_a_cast_nearly_along_a_surface_ends_within_a_tolerance_across_it() {
    for half in [1.0, 5.0, 50.0, 500.0] {
        for collider in &colliders(half) {
            let is_cylinder = collider.shape.as_cylinder().is_some();
            let round = half * f32::from(u8::from(is_cylinder));
            for (angle, by) in ANGLES
                .into_iter()
                .flat_map(|angle| [0, 1, 2, 3].map(|by| (angle, by)))
            {
                let case = format!("{} m, {}, {angle}, {by}", 2.0 * half, collider.name);
                nearly_along(half, collider, by, angle).check(&case, half, round);
            }
        }
    }
}

fn nearly_along(half: f32, collider: &Collider, by: usize, angle: f32) -> Across {
    let (_, shape, depth) = &shapes()[by];
    let mut numbers = Numbers(7 + by as u32);
    let mut across = Across::default();
    for index in 0..60 {
        let turn = if index / 4 % 3 == 2 {
            numbers.turn()
        } else {
            Quat::IDENTITY
        };
        let (place, normal) = (collider.place)(&mut numbers);
        let to = way(normal, numbers.turn() * Vec3::X, angle);
        let map = shape.as_support_map().expect("a convex shape");
        let low = turn * map.local_support_point(turn.inverse() * -normal);
        let length = [0.07, 1.0, 10.0, 100.0][index % 4];
        let keep = 0.02;
        let start = place * half - low + normal * keep - to * length;
        let pose = Pose::from_parts(start, turn);
        let longest = length + 5.0;
        let truth = match collider.round {
            Some(round) => meets_round(by, round, (&pose, to), (keep, longest.into())),
            None => {
                let down = depth(turn.as_dquat().normalize().inverse() * DVec3::NEG_Y);
                let height = f64::from(start.y) - f64::from(half) - down - f64::from(keep);
                Some(height / -f64::from(to.y))
            }
        };
        // Some start nearer than that already.
        let Some(truth) = truth.filter(|truth| *truth > 0.0) else {
            continue;
        };
        let options = ShapeCastOptions {
            target_distance: keep,
            ..ShapeCastOptions::with_max_time_of_impact(longest + 5.0)
        };
        let hit = hit((&pose, to), &*collider.shape, &**shape, options);
        let hit = hit.unwrap_or_else(|| panic!("{half} {} {angle} {by} {index}", collider.name));
        across.add(truth, &hit, (normal, to));
    }
    across
}

/// A ball along the side of a cone, in the plane of its axis, where the side is a line.
#[test]
fn req_phys_018_a_cast_nearly_along_a_cone_ends_within_a_tolerance_across_it() {
    let ball = Ball::new(0.4);
    for half in [1.0_f32, 5.0, 25.0, 500.0] {
        let cone = Cone::new(half, half);
        for angle in ANGLES {
            let mut numbers = Numbers(7);
            let mut across = Across::default();
            for index in 0..120 {
                let turn = numbers.next(-3.0, 3.0);
                let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                // The side goes from the rim, `half` out and `half` down, to the tip.
                let normal = (out * 2.0 + Vec3::Y).normalize();
                let aside = [1.0, -1.0][index % 2] * (Vec3::Y * 2.0 - out);
                let to = way(normal, aside, angle);
                let part = numbers.next(0.3, 0.7);
                let place = out * half * (1.0 - part) + Vec3::Y * half * (2.0 * part - 1.0);
                let start = place + normal * 0.4 - to * [0.07, 1.0, 10.0, 100.0][index / 2 % 4];
                let (from, way) = (DVec3::from(start), DVec3::from(to));
                let height = |at: DVec3, out: DVec3| (at.dot(out) * 2.0 + at.y) / 5.0_f64.sqrt();
                let out = DVec3::from(out);
                let gap = height(from, out) - f64::from(half) / 5.0_f64.sqrt() - f64::from(0.4_f32);
                let truth = gap / -height(way, out);
                let options = ShapeCastOptions::with_max_time_of_impact(200.0);
                let hit = hit((&Pose::from_translation(start), to), &cone, &ball, options);
                across.add(truth, &hit.expect("it meets the side"), (normal, to));
            }
            across.check(&format!("{} m, cone, {angle}", 2.0 * half), half, half);
        }
    }
}

/// A shape that starts inside its skin over a mesh and slides on meets the next triangle at the
/// edge of that skin, which is round: the normal leans by the root of twice the depth over the
/// skin. At the skin or above it that is nothing.
#[test]
fn req_phys_018_a_slide_inside_the_skin_leans_the_normal_at_a_seam_by_no_more_than_its_depth() {
    let mesh = squares();
    for inside in [0.000_001_f32, 0.000_01, 0.000_06, 0.0001, 0.001] {
        let least = (2.0 * inside / 0.02).sqrt().to_degrees();
        for (name, shape, depth) in &shapes() {
            let rest = depth(DVec3::NEG_Y) as f32 + 0.02 - inside;
            let most = largest_lean((&*mesh, &**shape), rest);
            println!("{inside} {name}: {most} degrees, and {least} of its depth");
            assert!(most < least + 0.9, "{inside} {name}: {most} degrees");
        }
    }
}

/// In degrees, over slides of 0.3 m, level or down by a little.
fn largest_lean((mesh, shape): (&dyn Shape, &dyn Shape), height: f32) -> f32 {
    let mut numbers = Numbers(13);
    let mut most = 0.0_f32;
    for index in 0..4000 {
        let down = [0.0_f32, 0.0001, 0.001, 0.01][index % 4];
        let angle = numbers.next(-3.0, 3.0);
        let to = Vec3::new(0.3 * angle.cos(), -down, 0.3 * angle.sin());
        let place = Vec3::new(numbers.next(-5.0, 5.0), height, numbers.next(-5.0, 5.0));
        let options = ShapeCastOptions {
            target_distance: 0.02,
            stop_at_penetration: false,
            ..ShapeCastOptions::with_max_time_of_impact(1.0)
        };
        if let Some(hit) = hit((&Pose::from_translation(place), to), mesh, shape, options) {
            most = most.max(hit.normal1.angle_between(Vec3::Y).to_degrees());
        }
    }
    most
}
