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
        let hit = DISPATCHER.cast_shapes(&pose, to, ground, &**shape, options);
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

/// When a box that comes down meets a segment: a corner of the box comes to the segment, or an
/// end of the segment to a side of the box.
fn comes_down(corners: [DVec2; 4], ends: [DVec2; 2]) -> Option<f64> {
    let over = |point: DVec2, [a, b]: [DVec2; 2]| {
        let part = (point.x - a.x) / (b.x - a.x);
        (0.0..=1.0)
            .contains(&part)
            .then(|| point.y - a.y - (b.y - a.y) * part)
    };
    let next = [corners[1], corners[2], corners[3], corners[0]];
    let sides = corners.into_iter().zip(next);
    let by_end = sides.flat_map(|(a, b)| ends.map(|end| over(end, [a, b]).map(|high| -high)));
    let by_corner = corners.map(|corner| over(corner, ends));
    let times = by_end
        .chain(by_corner)
        .flatten()
        .filter(|time| *time >= 0.0);
    times.min_by(f64::total_cmp)
}

/// A box that is turned a tenth of a degree from a slope of 100 m comes down at an end of the
/// slope, with its lowest corner over it or beside it.
#[test]
fn req_phys_018_a_box_in_2d_meets_the_end_of_a_slope_and_not_the_line_beyond_it() {
    let half = Vec2::new(0.9, 0.3);
    let mut beside = 0;
    for degrees in [-30.0_f32, -10.0, 0.0, 10.0, 30.0] {
        let along = Vec2::from_angle(degrees.to_radians());
        let slope = Segment::new(along * -50.0, along * 50.0);
        for number in 0..400_u16 {
            let part = f32::from(number % 100) / 99.0;
            let end = if number < 200 { 50.0 } else { -50.0 };
            let lean = if number % 200 < 100 { 0.1_f32 } else { -0.1 };
            let turn = Vec2::from_angle((degrees + lean).to_radians());
            let start = along * (end + 2.4 * part - 1.2) + Vec2::Y * 5.0;
            let pose = Pose::new(start, turn.to_angle());
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
                let turn = DVec2::from(Vec2::new(pose.rotation.re, pose.rotation.im)).normalize();
                DVec2::from(start) + turn.rotate(DVec2::new(x, y) * DVec2::from(half))
            });
            let truth = comes_down(corners, [slope.a, slope.b].map(DVec2::from));
            let options = ShapeCastOptions::with_max_time_of_impact(20.0);
            let shape = Cuboid::new(half);
            let hit = DISPATCHER.cast_shapes(&pose, Vec2::NEG_Y, &slope, &shape, options);
            let hit = hit.expect("a pair that the library knows");
            let time = hit.map(|hit| f64::from(hit.time_of_impact));
            let case = format!("{degrees} {number}: {time:?} {truth:?}");
            assert_eq!(time.is_some(), truth.is_some(), "{case}");
            let error = time.zip(truth).map_or(0.0, |(time, truth)| time - truth);
            assert!(error.abs() < 0.0001, "{case}");
            beside += usize::from(truth.is_none());
        }
    }
    assert!(beside > 0, "some boxes fall past the slope");
}

/// A character in 2D at a wall of 100 m, that goes along it and into it by a little.
#[test]
fn req_phys_020_no_cast_in_2d_along_a_large_wall_misses_it() {
    for half in [4.0_f32, 50.0, 500.0] {
        let line = Segment::new(Vec2::new(-half, 0.0), Vec2::new(half, 0.0));
        let slab = Cuboid::new(Vec2::new(half, 0.5));
        let walls: [(&dyn Shape, f32); 2] = [(&slab, 0.5), (&line, 0.0)];
        for (wall, top) in walls {
            for (shape, depth) in &shapes() {
                let height = top + depth(DVec2::NEG_Y) as f32;
                let cast = |way| along_a_wall((wall, half), (&**shape, height), way);
                [(0.05, 0.05), (0.3, 0.001), (0.07, 0.005), (2.0, 0.05)].map(cast);
            }
        }
    }
}

/// Casts a shape that rests at `height` from 500 places near its skin of 0.02 m.
fn along_a_wall(
    (wall, half): (&dyn Shape, f32),
    (shape, height): (&dyn Shape, f32),
    (along, into): (f32, f32),
) {
    for number in 0..500_u16 {
        let part = f32::from(number) / 499.0;
        let over = 0.02 + 0.0005 * (2.0 * (7.3 * part).fract() - 1.0);
        let place = (half - 3.0) * (2.0 * part - 1.0) - 0.5 * along;
        let into = into + 0.0005;
        let options = ShapeCastOptions {
            target_distance: 0.02,
            stop_at_penetration: false,
            ..ShapeCastOptions::with_max_time_of_impact(1.0)
        };
        let pose = Pose::new(Vec2::new(place, height + over), 0.0);
        let hit = DISPATCHER.cast_shapes(&pose, Vec2::new(along, -into), wall, shape, options);
        let hit = hit.expect("a pair that the library knows");
        let hit = hit.expect("the wall is met");
        let too_far = hit.time_of_impact * into - (over - 0.02).max(0.0);
        assert!(too_far < 0.0002, "{half} {along} {into}: {too_far}");
    }
}
