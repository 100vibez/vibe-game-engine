//! A shape that is moved in a straight line gives the first collider it touches
//! (REQ-PHYS-018).

mod common;

use common::*;
use glam::{Quat, Vec3};
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// How close a computed length or coordinate must be to the expected one.
const CLOSE: f32 = 1e-3;

fn close(a: Vec3, b: Vec3) -> bool {
    a.abs_diff_eq(b, CLOSE)
}

/// Casts a shape that is not turned, with no filter.
fn cast(app: &App, shape: &ColliderShape, from: Vec3, to: Vec3, max: f32) -> Option<ShapeHit> {
    let filter = QueryFilter::new();
    physics(app).shape_cast(shape, from, Quat::IDENTITY, to, max, &filter)
}

#[test]
fn req_phys_018_a_sphere_falls_onto_a_box() {
    let mut app = app_without_gravity();
    let floor = collider_at(&mut app, Vec3::ZERO, Collider::cuboid(1.0, 1.0, 1.0));
    steps(&mut app, 1);

    let ball = ColliderShape::sphere(0.5);
    let hit = cast(&app, &ball, Vec3::new(0.2, 5.0, 0.0), Vec3::NEG_Y, 10.0);
    let hit = hit.expect("the sphere lands on the box");
    assert_eq!(hit.entity, floor);
    assert!((hit.distance - 3.5).abs() < CLOSE, "{}", hit.distance);
    assert!(close(hit.point, Vec3::new(0.2, 1.0, 0.0)), "{}", hit.point);
    assert!(close(hit.normal, Vec3::Y), "{}", hit.normal);
    // Not far enough to reach it.
    assert_eq!(
        cast(&app, &ball, Vec3::new(0.2, 5.0, 0.0), Vec3::NEG_Y, 3.4),
        None
    );
}

#[test]
fn req_phys_018_a_sphere_meets_a_sphere_on_the_line_between_their_centres() {
    let mut app = app_without_gravity();
    collider_at(&mut app, Vec3::ZERO, Collider::sphere(1.0));
    steps(&mut app, 1);

    let ball = ColliderShape::sphere(0.5);
    let hit = cast(&app, &ball, Vec3::new(5.0, 0.5, 0.0), Vec3::NEG_X, 10.0);
    let hit = hit.expect("the spheres meet");
    // The centres are 1.5 apart when they touch: x² + 0.5² = 1.5².
    let centre = Vec3::new(2f32.sqrt(), 0.5, 0.0);
    let normal = centre / 1.5;
    assert!(
        (hit.distance - (5.0 - centre.x)).abs() < CLOSE,
        "{}",
        hit.distance
    );
    assert!(close(hit.normal, normal), "{}", hit.normal);
    assert!(close(hit.point, normal), "{}", hit.point);
}

#[test]
fn req_phys_018_a_capsule_hits_a_wall_in_its_way_and_misses_one_beside_it() {
    let mut app = app_without_gravity();
    let wall = Collider::cuboid(0.5, 2.0, 1.0);
    let wall = collider_at(&mut app, Vec3::new(2.0, 0.0, 0.0), wall);
    steps(&mut app, 1);

    let body = ColliderShape::capsule(0.5, 0.25);
    let hit = cast(&app, &body, Vec3::new(-5.0, 0.0, 0.0), Vec3::X, 20.0);
    let hit = hit.expect("the capsule hits the wall");
    assert_eq!(hit.entity, wall);
    assert!((hit.distance - 6.25).abs() < CLOSE, "{}", hit.distance);
    assert!((hit.point.x - 1.5).abs() < CLOSE, "{}", hit.point);
    assert!(close(hit.normal, Vec3::NEG_X), "{}", hit.normal);

    // Beside the wall: 1.25 from its side, more than the radius.
    let beside = Vec3::new(-5.0, 0.0, 1.3);
    assert_eq!(cast(&app, &body, beside, Vec3::X, 20.0), None);
    // Short of the wall.
    assert_eq!(
        cast(&app, &body, Vec3::new(-5.0, 0.0, 0.0), Vec3::X, 6.0),
        None
    );
}

#[test]
fn req_phys_018_a_turned_box_lands_on_its_corner() {
    let mut app = app_without_gravity();
    let floor = Collider::cuboid(5.0, 0.5, 5.0);
    collider_at(&mut app, Vec3::new(0.0, -0.5, 0.0), floor);
    steps(&mut app, 1);

    let cube = ColliderShape::cuboid(0.5, 0.5, 0.5);
    let turn = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    let filter = QueryFilter::new();
    let from = Vec3::new(0.0, 5.0, 0.0);
    let hit = physics(&app).shape_cast(&cube, from, turn, Vec3::NEG_Y, 10.0, &filter);
    let hit = hit.expect("the box lands");
    // Turned by 45°, the lowest corner is 0.5·√2 under the centre.
    let expected = 5.0 - 0.5 * 2f32.sqrt();
    assert!((hit.distance - expected).abs() < CLOSE, "{}", hit.distance);
    assert!(close(hit.normal, Vec3::Y), "{}", hit.normal);
}

#[test]
fn req_phys_018_a_shape_that_starts_in_a_collider_hits_it_at_zero() {
    let mut app = app_without_gravity();
    let block = collider_at(&mut app, Vec3::ZERO, Collider::cuboid(1.0, 1.0, 1.0));
    steps(&mut app, 1);

    let ball = ColliderShape::sphere(0.5);
    let hit = cast(&app, &ball, Vec3::new(0.0, 1.2, 0.0), Vec3::Y, 10.0);
    let hit = hit.expect("the sphere starts in the box");
    assert_eq!((hit.entity, hit.distance), (block, 0.0));
}

#[test]
fn req_phys_018_no_hit_for_a_shape_that_cannot_be_built_or_a_zero_direction() {
    let mut app = app_without_gravity();
    collider_at(&mut app, Vec3::ZERO, Collider::cuboid(1.0, 1.0, 1.0));
    steps(&mut app, 1);

    let from = Vec3::new(0.0, 5.0, 0.0);
    let no_points = ColliderShape::ConvexHull { points: Vec::new() };
    assert_eq!(cast(&app, &no_points, from, Vec3::NEG_Y, 10.0), None);
    let ball = ColliderShape::sphere(0.5);
    assert_eq!(cast(&app, &ball, from, Vec3::ZERO, 10.0), None);
    // The length of the direction does not matter.
    let long = cast(&app, &ball, from, Vec3::new(0.0, -7.0, 0.0), 10.0);
    let long = long.expect("the sphere lands");
    assert!((long.distance - 3.5).abs() < CLOSE, "{}", long.distance);
}

/// Criterion 7, through the queries of the world: a slanted cast of 400 m onto a level side of
/// 100 m, of a box and of a mesh.
#[test]
fn req_phys_018_a_long_cast_onto_a_large_side_is_exact_to_a_millimetre() {
    let corners = [(-50.0, -50.0), (50.0, -50.0), (50.0, 50.0), (-50.0, 50.0)];
    let vertices = corners.map(|(x, z)| Vec3::new(x, 0.5, z)).to_vec();
    let indices = vec![[0, 2, 1], [0, 3, 2]];
    let mesh = Collider::new(ColliderShape::TriMesh { vertices, indices });
    for ground in [Collider::cuboid(50.0, 0.5, 50.0), mesh] {
        let mut app = app_without_gravity();
        let ground = collider_at(&mut app, Vec3::ZERO, ground);
        steps(&mut app, 1);
        for index in 0_u8..100 {
            let part = f32::from(index) / 99.0;
            let to = Vec3::new((9.0 * part).cos(), -1.0, (9.0 * part).sin()).normalize();
            let place = Vec3::new(
                80.0 * part - 40.0,
                0.5 + 0.4,
                60.0 * (5.7 * part).sin() * 0.7,
            );
            let from = place - to * 400.0;
            let hit = cast(&app, &ColliderShape::sphere(0.4), from, to, 500.0);
            let hit = hit.expect("the sphere lands");
            assert_eq!(hit.entity, ground);
            let truth = (f64::from(from.y) - 0.5 - 0.4) / -f64::from(to.y);
            let error = (f64::from(hit.distance) - truth).abs();
            assert!(error < 0.001, "{index}: {error} m");
            assert!(close(hit.normal, Vec3::Y), "{index}: {}", hit.normal);
        }
    }
}

/// Criterion 7 for colliders that are turned and scaled, near the origin and a kilometre from
/// it: a sphere is cast at a side along its normal and at a slant.
#[test]
fn req_phys_018_a_cast_onto_a_turned_and_scaled_collider_is_exact_to_a_millimetre() {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let level = |y: f32| corners.map(|(x, z)| Vec3::new(x, y, z));
    let mesh = ColliderShape::TriMesh {
        vertices: level(1.0).to_vec(),
        indices: vec![[0, 2, 1], [0, 3, 2]],
    };
    let hull = ColliderShape::ConvexHull {
        points: [level(-1.0), level(1.0)].concat(),
    };
    let colliders = [
        Collider::cuboid(1.0, 1.0, 1.0),
        Collider::new(mesh),
        Collider::new(hull),
    ];
    for collider in colliders {
        for centre in [Vec3::ZERO, Vec3::new(1000.0, 20.0, -800.0)] {
            for turn in [Quat::IDENTITY, Quat::from_rotation_z(0.6)] {
                let turn = turn * Quat::from_rotation_x(0.3);
                let place = Transform::from_position(centre)
                    .with_rotation(turn)
                    .with_scale(Vec3::new(40.0, 5.0, 30.0));
                casts_onto_the_top(collider.clone(), place);
            }
        }
    }
}

/// Casts a sphere from 100 m onto the upper side of a collider, which is at 1 before the scale.
fn casts_onto_the_top(collider: Collider, transform: Transform) {
    let mut app = app_without_gravity();
    app.world_mut()
        .spawn((transform, RigidBodyType::Static, collider));
    steps(&mut app, 1);
    let (centre, turn) = (transform.position, transform.rotation);
    let normal = turn * Vec3::Y;
    for index in 0_u8..60 {
        let part = f32::from(index) / 59.0;
        let place = Vec3::new(60.0 * part - 30.0, 5.0, 20.0 * (9.0 * part).sin());
        let to = Vec3::new((7.0 * part).cos() * part, -1.0, part * 0.5).normalize();
        let (place, to) = (centre + turn * place, turn * to);
        let from = place + normal * 0.4 - to * 100.0;
        let hit = cast(&app, &ColliderShape::sphere(0.4), from, to, 200.0);
        let hit = hit.expect("the sphere lands");
        let normal = normal.as_dvec3();
        let height = (from.as_dvec3() - centre.as_dvec3()).dot(normal);
        let truth = (height - 5.0 - 0.4) / -to.as_dvec3().dot(normal);
        let error = (f64::from(hit.distance) - truth).abs();
        assert!(error < 0.001, "{centre} {turn} {index}: {error} m");
        assert!(hit.normal.as_dvec3().distance(normal) < 0.0001, "{index}");
    }
}
