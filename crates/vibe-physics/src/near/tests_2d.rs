//! How far off a cast in 2D is, against the line of the side that the shape meets, in `f64`
//! (REQ-PHYS-018, criterion 7).

use glam::{DVec2, Vec2};

use super::*;
use crate::rapier::parry::shape::{Ball, Cuboid, Segment};

/// The shapes that move, each with the depth of its lowest point along a direction in its own
/// frame.
type Moved = (Box<dyn Shape>, fn(DVec2) -> f64);

fn shapes() -> [Moved; 2] {
    let half = Vec2::new(0.3, 0.9);
    [
        (Box::new(Ball::new(0.4)), |_| f64::from(0.4_f32)),
        (Box::new(Cuboid::new(half)), |to| {
            to.abs().dot(DVec2::from(Vec2::new(0.3, 0.9)))
        }),
    ]
}

/// The largest error of casts of `length` onto a level side at height `top`.
fn most(ground: &dyn Shape, (half, top): (f32, f32), by: usize, length: f32) -> f64 {
    let (shape, depth) = &shapes()[by];
    let mut most = 0.0_f64;
    for number in 0..500_u16 {
        let part = f32::from(number) / 499.0;
        let to = Vec2::new(2.0 * part - 1.0, -0.8).normalize();
        let turn = Vec2::from_angle(37.0 * part);
        // Down, in the frame of the shape.
        let (cos, sin) = (f64::from(turn.x), f64::from(turn.y));
        let depth = depth(DVec2::new(-sin, -cos));
        let place = Vec2::new((half - 1.9) * (2.0 * (7.3 * part).fract() - 1.0), top);
        let start = place + Vec2::Y * depth as f32 - to * length;
        let truth = (f64::from(start.y) - f64::from(top) - depth) / -f64::from(to.y);
        let options = ShapeCastOptions::with_max_time_of_impact(length + 2.0);
        let pose = Pose::new(start, turn.to_angle());
        let hit = NEAR.cast_shapes(&pose, to, ground, &**shape, options);
        let hit = hit.expect("a pair that the library knows");
        let hit = hit.expect("the shape meets the ground");
        most = most.max((f64::from(hit.time_of_impact) - truth).abs());
    }
    most
}

#[test]
fn req_phys_018_a_cast_in_2d_is_exact_to_a_millimetre_on_any_side_from_any_distance() {
    for half in [2.0, 50.0, 500.0] {
        let line = Segment::new(Vec2::new(-half, 0.0), Vec2::new(half, 0.0));
        let slab = Cuboid::new(Vec2::new(half, 0.5));
        for length in [1.0, 10.0, 100.0, 400.0] {
            for by in 0..shapes().len() {
                let off = [
                    most(&slab, (half, 0.5), by, length),
                    most(&line, (half, 0.0), by, length),
                ];
                let case = format!("{half} m, shape {by}, {length} m");
                assert!(off[0] < 0.001 && off[1] < 0.001, "{case}: {off:?} m");
            }
        }
    }
}
