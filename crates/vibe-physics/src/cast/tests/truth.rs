//! When a shape meets a collider, solved in `f64` without the search.

use super::*;

/// How far a point is from a shape without its radius, in the frame of the shape, and the radius.
type Core = (fn(DVec3) -> f64, f32);

/// The shapes of [`shapes`].
fn cores() -> [Core; 4] {
    [
        (|point| point.length(), 0.4),
        (
            |point| {
                let half = f64::from(0.6_f32);
                (point - DVec3::Y * point.y.clamp(-half, half)).length()
            },
            0.3,
        ),
        (
            |point| {
                let half = DVec3::from(Vec3::new(0.3, 0.9, 0.3));
                (point.abs() - half).max(DVec3::ZERO).length()
            },
            0.0,
        ),
        (
            |point| {
                let out = point.x.hypot(point.z) - f64::from(0.3_f32);
                let up = point.y.abs() - f64::from(0.9_f32);
                out.max(0.0).hypot(up.max(0.0))
            },
            0.0,
        ),
    ]
}

/// The lowest value of a function with one valley, and where it is.
pub(super) fn lowest(mut from: f64, mut to: f64, of: impl Fn(f64) -> f64) -> (f64, f64) {
    for _ in 0..60 {
        let third = (to - from) / 3.0;
        if of(from + third) < of(to - third) {
            to -= third;
        } else {
            from += third;
        }
    }
    let place = f64::midpoint(from, to);
    (place, of(place))
}

/// The first time at which `gap` is zero, up to `longest`. `None` when it stays above.
pub(super) fn first_time(gap: impl Fn(f64) -> f64, longest: f64) -> Option<f64> {
    if gap(0.0) <= 0.0 {
        return Some(0.0);
    }
    let (mut after, least) = lowest(0.0, longest, &gap);
    if least > 0.0 {
        return None;
    }
    let mut before = 0.0;
    for _ in 0..60 {
        let middle = f64::midpoint(before, after);
        if gap(middle) > 0.0 {
            before = middle;
        } else {
            after = middle;
        }
    }
    Some(after)
}

/// When the shape `by` of [`shapes`] is `keep` from a round collider: all points that are
/// `radius` or less from an upright line of twice `half`.
pub(super) fn meets_round(
    by: usize,
    (half, radius): (f32, f32),
    (pose, to): (&Pose, Vec3),
    (keep, longest): (f32, f64),
) -> Option<f64> {
    let (core, own) = cores()[by];
    let turn = pose.rotation.as_dquat().normalize().inverse();
    let radii = f64::from(radius) + f64::from(own) + f64::from(keep);
    let gap = |time: f64| {
        let here = DVec3::from(pose.translation) + DVec3::from(to) * time;
        let from = |height: f64| core(turn * (DVec3::Y * height - here));
        let half = f64::from(half);
        let near = if half == 0.0 {
            from(0.0)
        } else {
            lowest(-half, half, from).1
        };
        near - radii
    };
    first_time(gap, longest)
}
