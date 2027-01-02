//! Ground from a grid of heights as a collider (REQ-PHYS-046).

mod common;
mod kart;

use common::*;
use glam::{Quat, Vec3};
use kart::*;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// A grid of `cells` by `cells` cells of `spacing` m around the origin, with the height
/// that `height` gives for x and z, and the cells in `holes` (by column and row) cut out.
fn grid(
    cells: u32,
    spacing: f32,
    height: impl Fn(f32, f32) -> f32,
    holes: &[[u32; 2]],
) -> Collider {
    let posts = cells + 1;
    let half = cells as f32 * spacing / 2.0;
    let place = |index: u32| index as f32 * spacing - half;
    let heights: Vec<f32> = (0..posts * posts)
        .map(|post| height(place(post % posts), place(post / posts)))
        .collect();
    let holes: Vec<bool> = (0..cells * cells)
        .map(|cell| holes.contains(&[cell % cells, cell / cells]))
        .collect();
    let grid = HeightGrid {
        posts: [posts, posts],
        spacing,
        heights: &heights,
        holes: &holes,
    };
    Collider::heights(&grid).expect("a grid that can be a collider")
}

fn level(cells: u32, spacing: f32) -> Collider {
    grid(cells, spacing, |_, _| 0.0, &[])
}

fn lay(app: &mut App, ground: Collider) {
    app.world_mut().spawn((Transform::default(), ground));
    steps(app, 1);
}

#[test]
fn req_phys_046_the_heights_are_where_their_rows_and_columns_say() {
    // Rows go to +z and columns to +x: the plane rises 0.1 m a metre along x and falls
    // 0.3 m a metre along z.
    let plane = |x: f32, z: f32| 0.1 * x - 0.3 * z + 2.0;
    let mut app = app();
    lay(&mut app, grid(64, 0.5, plane, &[]));
    for place in 0..400 {
        let (x, z) = (
            (place % 20) as f32 * 1.37 - 13.0,
            (place / 20) as f32 * 1.41 - 13.4,
        );
        let from = Vec3::new(x, 30.0, z);
        let ray = physics(&app).ray_cast(from, Vec3::NEG_Y, 100.0, true);
        let ray = ray.expect("the ground under a ray");
        assert!(
            (ray.point.y - plane(x, z)).abs() < 1e-4,
            "a ray at {x}, {z}: {ray:?}"
        );
        let ball = ColliderShape::Sphere { radius: 0.3 };
        let filter = QueryFilter::default();
        let cast =
            physics(&app).shape_cast(&ball, from, Quat::IDENTITY, Vec3::NEG_Y, 100.0, &filter);
        let cast = cast.expect("the ground under a ball");
        // On a slope the ball touches beside its middle: the point is on the plane there.
        let on_plane = plane(cast.point.x, cast.point.z);
        assert!(
            (cast.point.y - on_plane).abs() < 1e-4,
            "a ball at {x}, {z}: {cast:?}"
        );
        let normal = Vec3::new(-0.1, 1.0, 0.3).normalize();
        assert!(
            cast.normal.dot(normal) > 0.9999,
            "a ball at {x}, {z}: {cast:?}"
        );
    }
}

/// A box without friction of its own slides at 10 m/s over the ground for two seconds,
/// turned by `degrees` from the rows, `aside` m from the middle. Its largest rise or fall
/// in m after a second to come to rest.
fn slide(ground: Collider, degrees: f32, aside: f32) -> f32 {
    let mut app = app();
    lay(&mut app, ground);
    let turn = Quat::from_rotation_y(degrees.to_radians());
    let start = turn * Vec3::Z * 18.0 + Vec3::new(aside, 0.25, 0.0);
    let entity = app.world_mut().spawn((
        Transform::from_position(start),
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
    most
}

#[test]
fn req_phys_046_a_box_slides_over_the_borders_of_the_cells_without_a_hop() {
    for (cells, spacing) in [(64, 1.0_f32), (256, 0.25)] {
        for degrees in [0.0_f32, 17.0, 45.0, 80.0] {
            for aside in [0.0_f32, 0.137, 0.411, 0.959] {
                let most = slide(level(cells, spacing), degrees, aside);
                assert!(
                    most < 0.0005,
                    "posts {spacing} m apart, {degrees} degrees, {aside} m aside: the box rose or fell {} mm",
                    most * 1000.0
                );
            }
        }
    }
}

/// A vehicle drives at 20 m/s over level ground, turned by `degrees` from the rows: its
/// wheels touch where the ground is, and its body does not rise or fall.
fn drive_over_level_ground(cells: u32, spacing: f32, degrees: f32) {
    let speed = 20.0_f32;
    let mut app = app();
    lay(&mut app, level(cells, spacing));
    let turn = Quat::from_rotation_y(degrees.to_radians());
    let start = turn * Vec3::Z * (4.0 + speed * 0.5) + Vec3::X * 0.137;
    let at = Transform::from_position(start).with_rotation(turn);
    let entity = kart_with(&mut app, at, tune());
    app.world_mut()
        .insert(entity, Velocity::linear(turn * Vec3::NEG_Z * speed));
    steps(&mut app, 30);
    let height = body_position(&app, entity).y;
    for _ in 0..36 {
        steps(&mut app, 1);
        let what = format!("posts {spacing} m apart, {degrees} degrees");
        let wheels = &state(&app, entity).wheels;
        assert_eq!(wheels.len(), 4, "{what}: wheels of the vehicle");
        for wheel in wheels {
            assert!(wheel.ground.is_some(), "{what}: a wheel lost the ground");
            assert!(
                wheel.point.y.abs() < 1e-5,
                "{what}: a wheel touches at {}",
                wheel.point.y
            );
        }
        let moved = (body_position(&app, entity).y - height).abs();
        assert!(
            moved < 0.001,
            "{what}: the body rose or fell {} mm",
            moved * 1000.0
        );
    }
}

#[test]
fn req_phys_046_the_wheels_of_a_vehicle_meet_the_ground_where_its_heights_are() {
    for (cells, spacing) in [(128, 1.0_f32), (256, 0.25)] {
        for degrees in [0.0_f32, 17.0, 45.0] {
            drive_over_level_ground(cells, spacing, degrees);
        }
    }
}

#[test]
fn req_phys_046_a_body_falls_through_a_cell_without_ground_and_rests_beside_it() {
    let mut app = app();
    // The four cells around the origin are cut out: a hole of 4 m by 4 m.
    let holes = [[7, 7], [8, 7], [7, 8], [8, 8]];
    lay(&mut app, grid(16, 2.0, |_, _| 0.0, &holes));
    let mut ball = |at: Vec3| {
        app.world_mut().spawn((
            Transform::from_position(at),
            RigidBodyType::Dynamic,
            Collider::sphere(0.5),
        ))
    };
    let (over, beside) = (
        ball(Vec3::new(0.0, 1.0, 0.0)),
        ball(Vec3::new(6.0, 1.0, 0.0)),
    );
    steps(&mut app, 120);
    assert!(
        body_position(&app, over).y < -5.0,
        "the ball over the hole fell"
    );
    let rests = body_position(&app, beside).y;
    assert!(
        (rests - 0.5).abs() < 0.01,
        "the ball beside the hole rests at {rests}"
    );
    let ray = physics(&app).ray_cast(Vec3::new(0.5, 5.0, -0.5), Vec3::NEG_Y, 100.0, true);
    assert!(ray.is_none(), "a ray passes the hole: {ray:?}");
}

#[test]
fn req_phys_046_a_grid_that_cannot_be_a_collider_is_refused() {
    let heights = [0.0_f32; 9];
    let good = HeightGrid {
        posts: [3, 3],
        spacing: 1.0,
        heights: &heights,
        holes: &[],
    };
    assert!(Collider::heights(&good).is_some());
    let refused = |grid: HeightGrid<'_>| Collider::heights(&grid).is_none();
    assert!(
        refused(HeightGrid {
            posts: [1, 9],
            ..good
        }),
        "one post along x"
    );
    assert!(
        refused(HeightGrid {
            posts: [3, 4],
            ..good
        }),
        "heights for other posts"
    );
    assert!(
        refused(HeightGrid {
            spacing: 0.0,
            ..good
        }),
        "no spacing"
    );
    assert!(
        refused(HeightGrid {
            holes: &[true; 3],
            ..good
        }),
        "holes for other cells"
    );
    let broken = [0.0, f32::NAN, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    assert!(
        refused(HeightGrid {
            heights: &broken,
            ..good
        }),
        "a height that is no number"
    );
    what_a_scene_holds_makes_no_collider();
}

/// A scene does not hold the heights: what is read from one makes no collider.
fn what_a_scene_holds_makes_no_collider() {
    let read = ColliderShape::Heights(vibe_physics::HeightsShape::default());
    let mut app = app();
    let entity = app
        .world_mut()
        .spawn((Transform::default(), Collider::new(read)));
    steps(&mut app, 1);
    assert_eq!(counts(&app).1, 0, "no collider for {entity:?}");
}
