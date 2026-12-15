//! A body falls onto a box in the plane, and bodies of 2D and of 3D share an app
//! (REQ-PHYS-007, criteria 1 to 3 and 6).

use glam::{Quat, Vec2, Vec3};
use vibe_core::{App, CorePlugin, Phase, StepPoses, Transform};

use super::{app, app_without_gravity, physics, steps};
use crate::{Collider, PhysicsPlugin, RigidBodyType, Velocity};

#[test]
fn req_phys_007_a_body_falls_onto_a_box() {
    let mut app = app();
    let world = app.world_mut();
    // A box of 4 × 1 whose top is at y = 0, in front of the body.
    world.spawn((
        Transform::from_xyz(0.0, -0.5, 3.0),
        RigidBodyType::Static,
        Collider::cuboid(2.0, 0.5),
    ));
    let ball = world.spawn((
        Transform::from_xyz(0.5, 2.0, -7.0),
        RigidBodyType::Dynamic,
        Collider::circle(0.25),
    ));

    steps(&mut app, 120);

    // The ball fell and lies on the box, at the depth it had.
    let place = app
        .world()
        .get::<Transform>(ball)
        .expect("the ball is there");
    assert!((place.position.y - 0.25).abs() < 0.01, "{}", place.position);
    assert!((place.position.x - 0.5).abs() < 0.01, "{}", place.position);
    assert_eq!(place.position.z, -7.0);
}

#[test]
fn req_phys_007_the_transform_gets_x_y_and_the_angle_and_keeps_z() {
    let mut app = app_without_gravity();
    let start = Transform::from_xyz(0.0, 0.0, 5.0).with_scale(Vec3::splat(2.0));
    let entity = app.world_mut().spawn((
        start,
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5),
        Velocity::new(Vec2::new(1.0, 2.0), 1.0),
    ));

    // One second.
    steps(&mut app, 60);

    let place = app
        .world()
        .get::<Transform>(entity)
        .expect("the entity is there");
    let expected = Vec3::new(1.0, 2.0, 5.0);
    assert!(
        place.position.abs_diff_eq(expected, 0.01),
        "{}",
        place.position
    );
    assert_eq!(place.position.z, 5.0);
    let turned = Quat::from_rotation_z(1.0);
    assert!(
        place.rotation.abs_diff_eq(turned, 0.01),
        "{}",
        place.rotation
    );
    assert_eq!(place.scale, Vec3::splat(2.0));
}

/// An app with physics of both crates: a ball of each falls onto a ground of its crate.
fn app_with_both() -> (App, [vibe_core::ecs::Entity; 2]) {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(vibe_physics::PhysicsPlugin);
    app.add_plugin(PhysicsPlugin);
    let world = app.world_mut();
    world.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(2.0, 0.5),
    ));
    let flat = world.spawn((
        Transform::from_xyz(0.0, 2.0, -1.0),
        RigidBodyType::Dynamic,
        Collider::circle(0.25),
    ));
    world.spawn((
        Transform::from_xyz(10.0, -0.5, 0.0),
        vibe_physics::RigidBodyType::Static,
        vibe_physics::Collider::cuboid(2.0, 0.5, 2.0),
    ));
    let round = world.spawn((
        Transform::from_xyz(10.0, 2.0, 0.0),
        vibe_physics::RigidBodyType::Dynamic,
        vibe_physics::Collider::sphere(0.5),
    ));
    (app, [flat, round])
}

#[test]
fn req_phys_007_bodies_of_2d_and_3d_fall_in_one_app() {
    let (mut app, [flat, round]) = app_with_both();

    // While both fall, the poses for a picture between two steps hold both.
    steps(&mut app, 20);
    let poses = app.world().resource::<StepPoses>();
    assert!(poses.contains(flat) && poses.contains(round));

    steps(&mut app, 100);
    let at = |entity| {
        let transform = app.world().get::<Transform>(entity);
        transform.expect("the entity is there").position
    };
    assert!((at(flat).y - 0.25).abs() < 0.01, "{}", at(flat));
    assert_eq!(at(flat).z, -1.0);
    assert!((at(round).y - 0.5).abs() < 0.01, "{}", at(round));
    // Each body is in the world of its own crate only.
    let flat_world = physics(&app);
    let round_world = app.world().resource::<vibe_physics::PhysicsWorld>();
    assert!(flat_world.body_handle(flat).is_some());
    assert_eq!(flat_world.body_handle(round), None);
    assert!(round_world.body_handle(round).is_some());
    assert_eq!(round_world.body_handle(flat), None);
    assert_eq!(flat_world.bodies().len(), 2);
    assert_eq!(round_world.bodies().len(), 2);
}

/// An app with the plugins of physics: `true` for that of 2D, `false` for that of 3D, in
/// the order given. It reports systems with no order between them.
fn app_with_plugins(two_d: &[bool]) -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    for &two_d in two_d {
        if two_d {
            app.add_plugin(PhysicsPlugin);
        } else {
            app.add_plugin(vibe_physics::PhysicsPlugin);
        }
    }
    app.check_order(true);
    app
}

#[test]
fn req_phys_007_the_systems_of_2d_run_after_those_of_3d() {
    // The order in which the plugins are added does not matter.
    for plugins in [[false, true], [true, false]] {
        let mut app = app_with_plugins(&plugins);

        assert_eq!(app.unordered_systems(), []);
        let systems = app.systems();
        let (_, fixed) = systems
            .iter()
            .find(|(phase, _)| *phase == Phase::FixedStep)
            .expect("the phase has systems");
        let of_2d = |name: &String| name.contains("vibe_physics_2d::");
        let first_2d = fixed.iter().position(of_2d).expect("2D has systems");
        assert!(first_2d > 0, "{fixed:?}");
        assert!(fixed[first_2d..].iter().all(of_2d), "{fixed:?}");
    }
    // With one of the two, the order is that of one crate.
    for plugins in [[true], [false]] {
        let mut app = app_with_plugins(&plugins);
        assert_eq!(app.unordered_systems(), []);
        app.update();
    }
}
