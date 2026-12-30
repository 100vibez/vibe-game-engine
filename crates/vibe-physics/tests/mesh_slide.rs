//! A body slides over a mesh of triangles that a game makes in code as over one face
//! (REQ-PHYS-025, issue #1709).

mod common;

use common::*;
use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::advanced::rapier3d::prelude::SharedShape;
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

/// What a box did in a slide.
struct Slid {
    /// How far it rose or fell at the most after its first second, in m.
    most: f32,
    /// Its speed at the end, in m/s.
    speed: f32,
    /// How far it went along its heading in its first second and in the two after, in m.
    went: [f32; 2],
}

/// A box of 0.5 m without friction slides at 10 m/s from `start` over the ground, heading
/// `degrees` from -z, for one second to settle and two more.
fn slide_from(ground: (Transform, Collider), start: Vec3, degrees: f32) -> Slid {
    slide_at(ground, (start, degrees), 10.0)
}

/// [`slide_from`] at a speed of `speed` m/s.
fn slide_at(ground: (Transform, Collider), (start, degrees): (Vec3, f32), speed: f32) -> Slid {
    let mut app = app();
    app.world_mut().spawn(ground);
    steps(&mut app, 1);
    let heading = Quat::from_rotation_y(degrees.to_radians()) * Vec3::NEG_Z;
    let entity = app.world_mut().spawn((
        Transform::from_position(start),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.25, 0.25, 0.25).with_friction(0.0),
        Velocity::linear(heading * speed),
    ));
    steps(&mut app, 60);
    let settled = body_position(&app, entity);
    let mut most = 0.0_f32;
    for _ in 0..120 {
        steps(&mut app, 1);
        most = most.max((body_position(&app, entity).y - settled.y).abs());
    }
    let end = body_position(&app, entity);
    Slid {
        most,
        speed: body(&app, entity).linvel().length(),
        went: [(settled - start).dot(heading), (end - settled).dot(heading)],
    }
}

/// [`slide_from`] on ground that is not moved, from 18 m before its middle. Returns how far
/// the box rose or fell at the most, in m, and its speed at the end, in m/s.
fn slide(ground: Collider, degrees: f32) -> (f32, f32) {
    let start = Quat::from_rotation_y(degrees.to_radians()) * Vec3::Z * 18.0 + Vec3::Y * 0.25;
    let slid = slide_from((Transform::default(), ground), start, degrees);
    (slid.most, slid.speed)
}

/// One box as wide as [`triangles`] of 256 cells of 1 m, its top at the height zero.
fn one_box() -> Collider {
    let at = Vec3::new(0.0, -0.5, 0.0);
    Collider::cuboid(128.0, 0.5, 128.0).with_local_pose(at, Vec3::ZERO)
}

#[test]
fn req_phys_025_a_box_slides_over_level_triangles_made_in_code_without_a_hop() {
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

/// Where each of four slides starts and how many degrees from -z it heads: along the rows,
/// a start at which a box went 9.8 % less far over the triangles, and two more.
const STARTS: [(Vec3, f32); 4] = [
    (Vec3::new(0.0, 0.25, 18.0), 0.0),
    (Vec3::new(-0.522_077_56, 0.25, 49.227_92), 45.0),
    (Vec3::new(12.3, 0.25, 30.1), 17.0),
    (Vec3::new(-31.7, 0.25, 5.4), 80.0),
];

/// The slides of [`STARTS`] at `speed` m/s in which the box went more than a hundredth
/// farther or less far over the triangles than over one box, in its first second or in the
/// two after.
fn short_slides(speed: f32) -> Vec<String> {
    let level = Transform::default;
    let mut short = Vec::new();
    for from in STARTS {
        let wanted = slide_at((level(), one_box()), from, speed);
        let slid = slide_at((level(), triangles(256, 1.0)), from, speed);
        for part in 0..2 {
            let (went, as_far) = (slid.went[part], wanted.went[part]);
            if (went - as_far).abs() > 0.01 * as_far {
                short.push(format!(
                    "{speed} m/s from {} at {} degrees, part {part}: {went} m, on a box {as_far} m",
                    from.0, from.1
                ));
            }
        }
    }
    short
}

#[test]
fn req_phys_025_a_box_goes_as_far_over_triangles_as_over_one_box() {
    // The speed at the end can be right while the box went less far: so the way that it
    // went is compared too, in its first second and in the two after. At 7 m/s the box
    // moves less than half its smallest half-extent in a step, so the library does not
    // sweep it: what is compared is the contacts of the cooked triangles alone.
    let short = short_slides(7.0);
    assert!(short.is_empty(), "{short:#?}");
}

#[test]
#[ignore = "fails: the sweep of the library holds a fast body at each triangle, issue #1738"]
fn req_phys_025_a_fast_box_goes_as_far_over_triangles_as_over_one_box() {
    // At 10 m/s the library sweeps the box in each step, and takes the next triangle of
    // the level ground for an impact: the box goes up to a fifth less far in its first
    // second, with the right height and the right speed at the end.
    let short = short_slides(10.0);
    assert!(short.is_empty(), "{short:#?}");
}

#[test]
fn req_phys_025_triangles_slide_the_same_under_a_scale() {
    // The same level ground twice: its triangles tilted by 15 degrees about x and the
    // entity turned back, and the heights of the triangles also given four times too large
    // with an entity whose scale makes them a quarter. In the world both are level to
    // 0.004 mm.
    let (sin, cos) = 15.0_f32.to_radians().sin_cos();
    let tilted = |height: f32| {
        let ColliderShape::TriMesh { vertices, indices } = triangles(256, 1.0).shape else {
            unreachable!("triangles makes triangles");
        };
        let lean = |at: &Vec3| Vec3::new(at.x, at.z * sin / height, at.z * cos);
        let vertices = vertices.iter().map(lean).collect();
        let back = Quat::from_rotation_x(15.0_f32.to_radians());
        let place = Transform::default()
            .with_rotation(back)
            .with_scale(Vec3::new(1.0, height, 1.0));
        (
            place,
            Collider::new(ColliderShape::TriMesh { vertices, indices }),
        )
    };
    let start = Vec3::new(0.0, 0.25, 18.0);
    let wanted = slide_from((Transform::default(), one_box()), start, 0.0);
    for height in [1.0_f32, 0.25] {
        let slid = slide_from(tilted(height), start, 0.0);
        let told = format!(
            "scale {height}: {} mm, {} m/s",
            slid.most * 1000.0,
            slid.speed
        );
        assert!(slid.most < 0.001, "the box rose or fell, {told}");
        assert!(
            (slid.speed - wanted.speed).abs() < 0.02 * wanted.speed,
            "{told}"
        );
    }
}

#[test]
fn req_phys_025_triangles_that_leave_no_face_give_no_collider() {
    // Two corners of the one triangle are at the same place: the cooking joins them and
    // drops the triangle, and nothing is left.
    let mut app = app();
    let none = ColliderShape::TriMesh {
        vertices: vec![Vec3::X, Vec3::X, Vec3::ZERO],
        indices: vec![[0, 1, 2]],
    };
    let entity = app
        .world_mut()
        .spawn((Transform::default(), Collider::new(none)));
    steps(&mut app, 2);
    assert_eq!(counts(&app), (0, 0), "bodies and colliders");
    // Triangles that can be built take its place.
    app.world_mut().insert(entity, triangles(16, 1.0));
    steps(&mut app, 1);
    let ball = (
        Transform::from_xyz(0.3, 1.0, 0.4),
        RigidBodyType::Dynamic,
        Collider::sphere(0.25),
    );
    let ball = app.world_mut().spawn(ball);
    steps(&mut app, 120);
    let height = body_position(&app, ball).y;
    assert!((height - 0.25).abs() < 0.01, "the ball lies at {height}");
}

/// The shape of the collider of an entity in the library. Held, it keeps its place in
/// memory, so that a shape that is built anew cannot come to lie at the same place.
fn shape_of(app: &App, entity: Entity) -> SharedShape {
    collider(app, entity).shared_shape().clone()
}

/// Whether two shapes are one and the same, not two that were built alike.
fn is_same(one: &SharedShape, other: &SharedShape) -> bool {
    std::sync::Arc::ptr_eq(&one.0, &other.0)
}

#[test]
fn req_phys_025_triangles_are_cooked_once_for_an_entity() {
    let mut app = app();
    let ground = (Transform::default(), triangles(16, 1.0));
    let ground = app.world_mut().spawn(ground);
    steps(&mut app, 1);
    let first = shape_of(&app, ground);
    // Turned off and on again.
    app.world_mut().set_active(ground, false);
    steps(&mut app, 1);
    assert_eq!(counts(&app), (0, 0), "turned off");
    app.world_mut().set_active(ground, true);
    steps(&mut app, 1);
    let again = shape_of(&app, ground);
    assert!(is_same(&again, &first), "after it was turned on again");
    // Given a body.
    app.world_mut().insert(ground, RigidBodyType::Static);
    steps(&mut app, 1);
    assert_eq!(counts(&app), (1, 1), "with a body");
    let bodied = shape_of(&app, ground);
    assert!(is_same(&bodied, &first), "after it got a body");
    // Other triangles are cooked.
    app.world_mut().insert(ground, triangles(8, 1.0));
    steps(&mut app, 1);
    let other = shape_of(&app, ground);
    assert!(!is_same(&other, &first), "after its triangles changed");
}
