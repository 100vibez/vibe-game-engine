//! Tests of the parts that need no GPU.

use super::*;
use glam::Vec3;

#[test]
fn bounds_contain_their_points() {
    let points = [
        Vec3::ZERO,
        Vec3::new(2.0, 0.0, 0.0),
        Vec3::new(1.0, 3.0, 1.0),
    ];
    let bounds = Bounds::around(points.into_iter());
    for point in points {
        assert!(bounds.center.distance(point) <= bounds.radius + 1e-6);
        assert_eq!(bounds.box_distance(point), 0.0);
    }
    assert_eq!(bounds.half_size, Vec3::new(1.0, 1.5, 0.5));
    assert!((bounds.box_distance(Vec3::new(1.0, 5.0, 0.5)) - 2.0).abs() < 1e-6);
}

#[test]
fn bounds_follow_a_transform() {
    let bounds = Bounds {
        center: Vec3::X,
        radius: 1.0,
        half_size: Vec3::new(1.0, 0.5, 0.25),
    };
    let transform =
        Mat4::from_translation(Vec3::Y * 5.0) * Mat4::from_scale(Vec3::new(2.0, 1.0, 3.0));
    let moved = bounds.transformed(&transform);
    assert_eq!(moved.center, Vec3::new(2.0, 5.0, 0.0));
    assert!((moved.radius - 3.0).abs() < 1e-6);
    assert_eq!(moved.half_size, Vec3::new(2.0, 0.5, 0.75));
    // A quarter turn about y swaps the sizes along x and z.
    let turned = bounds.transformed(&Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2));
    assert!(turned
        .half_size
        .abs_diff_eq(Vec3::new(0.25, 0.5, 1.0), 1e-6));
}

#[test]
fn balls_that_meet_touch() {
    let ball = |x: f32| Bounds {
        center: Vec3::X * x,
        radius: 1.0,
        half_size: Vec3::ONE,
    };
    assert!(ball(0.0).touches(&ball(1.9)));
    assert!(!ball(0.0).touches(&ball(2.1)));
}
