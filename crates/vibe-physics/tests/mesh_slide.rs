//! A body slides over a mesh of triangles that a game makes in code as over one face
//! (REQ-PHYS-025, issue #1709).

mod common;

use common::*;
use glam::{Quat, Vec3};
use vibe_core::Transform;
use vibe_physics::prelude::*;

/// A level square of `cells` by `cells` cells of `spacing` m, two triangles a cell.
fn triangles(cells: u32, spacing: f32) -> Collider {
    let posts = cells + 1;
    let half = cells as f32 * spacing / 2.0;
    let place = |index: u32| index as f32 * spacing - half;
    let row = |z: u32| (0..posts).map(move |x| Vec3::new(place(x), 0.0, place(z)));
    let vertices = (0..posts).flat_map(row).collect();
    let cell = |index: u32| {
        let first = index / cells * posts + index % cells;
        [
            [first, first + posts, first + 1],
            [first + 1, first + posts, first + posts + 1],
        ]
    };
    let indices = (0..cells * cells).flat_map(cell).collect();
    Collider::new(ColliderShape::TriMesh { vertices, indices })
}

/// A box of 0.5 m without friction slides at 10 m/s over the ground for two seconds, after one
/// second to settle. Returns how far it rose or fell at the most, in m, and its speed at the
/// end, in m/s.
fn slide(ground: Collider, degrees: f32) -> (f32, f32) {
    let mut app = app();
    app.world_mut().spawn((Transform::default(), ground));
    steps(&mut app, 1);
    let turn = Quat::from_rotation_y(degrees.to_radians());
    let entity = app.world_mut().spawn((
        Transform::from_position(turn * Vec3::Z * 18.0 + Vec3::Y * 0.25),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.25, 0.25, 0.25).with_friction(0.0),
        Velocity::linear(turn * Vec3::NEG_Z * 10.0),
    ));
    steps(&mut app, 60);
    let height = body_position(&app, entity).y;
    let mut most = 0.0_f32;
    for _ in 0..120 {
        steps(&mut app, 1);
        most = most.max((body_position(&app, entity).y - height).abs());
    }
    (most, body(&app, entity).linvel().length())
}

#[test]
fn req_phys_025_a_box_slides_over_level_triangles_made_in_code_without_a_hop() {
    let one_box = || {
        let at = Vec3::new(0.0, -0.5, 0.0);
        Collider::cuboid(128.0, 0.5, 128.0).with_local_pose(at, Vec3::ZERO)
    };
    for degrees in [0.0_f32, 17.0, 45.0, 80.0] {
        let (_, wanted) = slide(one_box(), degrees);
        let (most, speed) = slide(triangles(256, 1.0), degrees);
        let told = format!("{degrees} degrees: {} mm, {speed} m/s", most * 1000.0);
        assert!(most < 0.001, "the box rose or fell, {told}");
        // The friction of the ground slows it as that of one box does.
        assert!(
            (speed - wanted).abs() < 0.02 * wanted,
            "{told}, on a box {wanted}"
        );
    }
}

#[test]
fn req_phys_025_triangles_made_in_code_stop_a_body_from_either_side() {
    // One square that stands upright, and a ball that flies at it from the front and from
    // the back: the winding of a triangle does not say which side is solid.
    let wall = || {
        let vertices = vec![
            Vec3::new(-2.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 4.0, 0.0),
            Vec3::new(-2.0, 4.0, 0.0),
        ];
        let indices = vec![[0, 1, 2], [0, 2, 3]];
        Collider::new(ColliderShape::TriMesh { vertices, indices })
    };
    for side in [1.0_f32, -1.0] {
        let mut app = app_without_gravity();
        app.world_mut().spawn((Transform::default(), wall()));
        steps(&mut app, 1);
        let ball = app.world_mut().spawn((
            Transform::from_xyz(0.3, 2.1, 3.0 * side),
            RigidBodyType::Dynamic,
            Collider::sphere(0.25),
            Velocity::linear(Vec3::new(0.0, 0.0, -4.0 * side)),
        ));
        steps(&mut app, 90);
        let place = body_position(&app, ball);
        assert!(place.z * side > 0.24, "from side {side} it went to {place}");
    }
}

/// The triangles of [`triangles`], built as they are given.
fn as_given(cells: u32, spacing: f32) -> Collider {
    let ColliderShape::TriMesh { vertices, indices } = triangles(cells, spacing).shape else {
        unreachable!("triangles makes triangles");
    };
    Collider::new(ColliderShape::TriMeshAsGiven { vertices, indices })
}

#[test]
fn req_phys_025_triangles_as_given_hold_a_body_and_are_not_cooked() {
    // A ball that falls on them comes to rest on them.
    let mut app = app();
    app.world_mut()
        .spawn((Transform::default(), as_given(16, 1.0)));
    steps(&mut app, 1);
    let ball = (
        Transform::from_xyz(0.3, 2.0, 0.4),
        RigidBodyType::Dynamic,
        Collider::sphere(0.25),
    );
    let ball = app.world_mut().spawn(ball);
    steps(&mut app, 180);
    let height = body_position(&app, ball).y;
    assert!((height - 0.25).abs() < 0.01, "the ball lies at {height}");
    // What the caller gives up: the box of the slide catches on their edges, as on every
    // mesh of triangles before issue #1709. It is the difference between the two shapes; if
    // the library ever slides over uncooked edges, this half of the test goes.
    let (most, speed) = slide(as_given(256, 1.0), 0.0);
    assert!(
        most > 0.05 && speed < 5.0,
        "{} mm, {speed} m/s",
        most * 1000.0
    );
}
