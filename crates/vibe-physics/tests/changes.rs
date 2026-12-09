//! What the game changes after creation reaches the simulation (REQ-PHYS-004).
#![cfg(feature = "3d")]

mod common;

use common::*;
use glam::Vec3;
use vibe_core::components::Parent;
use vibe_core::ecs::{Changed, Entity, Query, ResMut};
use vibe_core::{resource, App, Phase, Transform};
use vibe_physics::prelude::*;

fn position(app: &App, entity: Entity) -> Vec3 {
    let transform = app.world().get::<Transform>(entity);
    transform.expect("the entity has a transform").position
}

fn velocity(app: &App, entity: Entity) -> Vec3 {
    let velocity = app.world().get::<Velocity>(entity);
    velocity.expect("the entity has a velocity").linear
}

fn speed_of_body(app: &App, entity: Entity) -> Vec3 {
    let speed = body(app, entity).linvel();
    Vec3::new(speed.x, speed.y, speed.z)
}

fn ball(app: &mut App, at: Vec3) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(at),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
        Velocity::default(),
    ))
}

#[test]
fn req_phys_004_a_body_starts_with_the_velocity_it_is_spawned_with() {
    let mut app = app_without_gravity();
    let entity = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
        Velocity::linear(Vec3::new(3.0, 0.0, 0.0)),
    ));

    steps(&mut app, 1);
    assert!((position(&app, entity).x - 3.0 / 60.0).abs() < 1e-4);

    steps(&mut app, 59);
    assert!((position(&app, entity).x - 3.0).abs() < 1e-2);
    assert!((velocity(&app, entity).x - 3.0).abs() < 1e-4);
}

#[test]
fn req_phys_004_a_body_made_after_its_velocity_starts_with_it() {
    let mut app = app_without_gravity();
    let entity = app.world_mut().spawn((
        Transform::default(),
        Collider::sphere(0.5),
        Velocity::linear(Vec3::new(0.0, 0.0, 2.0)),
    ));
    steps(&mut app, 3);

    app.world_mut().insert(entity, RigidBodyType::Dynamic);
    steps(&mut app, 60);

    assert!((position(&app, entity).z - 2.0).abs() < 1e-2);
}

#[test]
fn req_phys_004_a_changed_velocity_is_the_velocity_of_the_next_step() {
    let mut app = app_without_gravity();
    let entity = ball(&mut app, Vec3::ZERO);
    steps(&mut app, 5);
    assert_eq!(position(&app, entity), Vec3::ZERO);

    app.world_mut()
        .insert(entity, Velocity::linear(Vec3::new(0.0, 6.0, 0.0)));
    steps(&mut app, 1);
    assert!((position(&app, entity).y - 0.1).abs() < 1e-4);
    assert!((speed_of_body(&app, entity).y - 6.0).abs() < 1e-4);

    // A velocity of zero stops the body.
    app.world_mut().insert(entity, Velocity::default());
    steps(&mut app, 10);
    assert!((position(&app, entity).y - 0.1).abs() < 1e-4);
    assert_eq!(speed_of_body(&app, entity), Vec3::ZERO);
}

#[test]
fn req_phys_004_a_velocity_of_zero_that_is_added_to_read_does_not_stop_the_body() {
    let mut app = app_without_gravity();
    let entity = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
        ExternalImpulse::linear(Vec3::X),
    ));
    steps(&mut app, 2);
    let speed = speed_of_body(&app, entity);
    assert!(speed.x > 0.1);

    app.world_mut().insert(entity, Velocity::default());
    steps(&mut app, 2);

    assert_eq!(speed_of_body(&app, entity), speed);
    assert_eq!(velocity(&app, entity), speed);
}

#[test]
fn req_phys_004_a_body_that_is_kinematic_by_velocity_is_driven_by_its_velocity() {
    let mut app = app();
    let entity = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::KinematicVelocityBased,
        Collider::sphere(0.5),
        Velocity::default(),
    ));
    steps(&mut app, 2);

    app.world_mut()
        .insert(entity, Velocity::linear(Vec3::new(1.0, 0.0, 0.0)));
    steps(&mut app, 60);

    let at = position(&app, entity);
    assert!((at.x - 1.0).abs() < 1e-2, "{at}");
    // Gravity does not move it.
    assert!(at.y.abs() < 1e-5);
}

#[test]
fn req_phys_004_a_kinematic_body_moved_by_its_transform_pushes_what_is_in_its_way() {
    let mut app = app_without_gravity();
    let world = app.world_mut();
    let pusher = world.spawn((
        Transform::default(),
        RigidBodyType::KinematicPositionBased,
        Collider::cuboid(0.5, 0.5, 0.5),
    ));
    let pushed = ball(&mut app, Vec3::new(1.5, 0.0, 0.0));
    steps(&mut app, 1);

    // 2 m in a second: the pusher reaches the ball after a quarter of it.
    for step in 1..=60 {
        let x = 2.0 * step as f32 / 60.0;
        let moved = Transform::from_xyz(x, 0.0, 0.0);
        app.world_mut().insert(pusher, moved);
        steps(&mut app, 1);
    }

    assert!((body_position(&app, pusher).x - 2.0).abs() < 1e-4);
    assert!((position(&app, pusher).x - 2.0).abs() < 1e-4);
    let pushed_to = position(&app, pushed).x;
    assert!(pushed_to > 2.9, "the ball is at {pushed_to}");
}

#[test]
fn req_phys_004_a_dynamic_body_is_put_where_its_transform_is_put() {
    let mut app = app();
    let entity = ball(&mut app, Vec3::new(0.0, 50.0, 0.0));
    steps(&mut app, 30);
    let speed = velocity(&app, entity);
    assert!(speed.y < -4.0);

    app.world_mut()
        .insert(entity, Transform::from_xyz(100.0, 20.0, -3.0));
    steps(&mut app, 1);

    // It is there, and it goes on falling from there.
    let at = position(&app, entity);
    assert_eq!((at.x, at.z), (100.0, -3.0));
    assert!(at.y < 20.0 && at.y > 19.8, "{at}");
    assert!(at.abs_diff_eq(body_position(&app, entity), 1e-6));

    steps(&mut app, 30);
    let at = position(&app, entity);
    assert_eq!((at.x, at.z), (100.0, -3.0));
    // It kept its speed of 5 m/s: half a second more is about 3.7 m.
    assert!((16.0..16.4).contains(&at.y), "{at}");
}

#[test]
fn req_phys_004_a_changed_transform_under_a_parent_is_a_place_in_the_world() {
    let mut app = app_without_gravity();
    let world = app.world_mut();
    let parent = world.spawn(Transform::from_xyz(10.0, 0.0, 0.0));
    let child = world.spawn((
        Transform::from_xyz(1.0, 0.0, 0.0),
        Parent(parent),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));
    steps(&mut app, 2);

    app.world_mut()
        .insert(child, Transform::from_xyz(0.0, 5.0, 0.0));
    steps(&mut app, 2);

    let at = body_position(&app, child);
    assert!(at.abs_diff_eq(Vec3::new(10.0, 5.0, 0.0), 1e-4), "{at}");
    let local = position(&app, child);
    assert!(local.abs_diff_eq(Vec3::new(0.0, 5.0, 0.0), 1e-4), "{local}");
}

#[test]
fn req_phys_004_a_collider_without_a_body_and_a_static_body_follow_their_transform() {
    let mut app = app();
    let world = app.world_mut();
    let alone = world.spawn((Transform::default(), Collider::sphere(0.5)));
    let fixed = world.spawn((
        Transform::from_xyz(0.0, 0.0, 20.0),
        RigidBodyType::Static,
        Collider::sphere(0.5),
    ));
    steps(&mut app, 1);
    assert_eq!(hit_from_above(&app, Vec3::ZERO), Some(alone));

    let world = app.world_mut();
    world.insert(alone, Transform::from_xyz(7.0, 0.0, 0.0));
    world.insert(fixed, Transform::from_xyz(-7.0, 0.0, 20.0));
    steps(&mut app, 1);

    assert_eq!(hit_from_above(&app, Vec3::ZERO), None);
    assert_eq!(hit_from_above(&app, Vec3::new(7.0, 0.0, 0.0)), Some(alone));
    assert_eq!(hit_from_above(&app, Vec3::new(0.0, 0.0, 20.0)), None);
    assert_eq!(
        hit_from_above(&app, Vec3::new(-7.0, 0.0, 20.0)),
        Some(fixed)
    );
}

#[test]
fn req_phys_004_a_changed_scale_gives_the_collider_its_new_size() {
    let mut app = app_without_gravity();
    let entity = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5),
    ));
    steps(&mut app, 1);
    let handle = physics(&app).collider_handle(entity);

    let bigger = Transform::default().with_scale(Vec3::new(4.0, 1.0, 2.0));
    app.world_mut().insert(entity, bigger);
    steps(&mut app, 1);

    let shape = collider(&app, entity).shape().as_cuboid();
    let half = shape.expect("the shape is a box").half_extents;
    assert_eq!((half.x, half.y, half.z), (2.0, 0.5, 1.0));
    assert_eq!(physics(&app).collider_handle(entity), handle);
}

#[test]
fn req_phys_004_a_changed_kind_changes_the_body_that_exists() {
    let mut app = app();
    let entity = ball(&mut app, Vec3::new(0.0, 50.0, 0.0));
    steps(&mut app, 10);
    let handle = physics(&app).body_handle(entity);

    app.world_mut().insert(entity, RigidBodyType::Static);
    steps(&mut app, 1);
    let held_at = position(&app, entity);
    steps(&mut app, 30);
    assert_eq!(position(&app, entity), held_at);
    assert_eq!(physics(&app).body_handle(entity), handle);

    app.world_mut().insert(entity, RigidBodyType::Dynamic);
    steps(&mut app, 30);
    assert!(position(&app, entity).y < held_at.y - 0.5);
    assert_eq!(physics(&app).body_handle(entity), handle);
}

/// How many components counted as changed in the last frame.
#[derive(Default)]
struct ChangedLast {
    transforms: usize,
    velocities: usize,
}
resource!(ChangedLast);

fn count_changes(
    transforms: Query<Entity, Changed<Transform>>,
    velocities: Query<Entity, Changed<Velocity>>,
    mut changed: ResMut<ChangedLast>,
) {
    changed.transforms = transforms.iter().count();
    changed.velocities = velocities.iter().count();
}

#[test]
fn req_phys_004_what_the_game_did_not_change_is_not_written() {
    let mut app = app();
    app.insert_resource(ChangedLast::default());
    app.add_system_in(Phase::Update, count_changes);
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(5.0, 0.5, 5.0),
    ));
    let ball = ball(&mut app, Vec3::new(0.0, 0.6, 0.0));

    // While the ball falls and settles, the simulation writes its components.
    steps(&mut app, 2);
    let changed = app.world().resource::<ChangedLast>();
    assert_eq!((changed.transforms, changed.velocities), (1, 1));

    // The library puts a body that stays at rest to sleep. A write to it would wake it.
    steps(&mut app, 600);
    assert!(body(&app, ball).is_sleeping());
    let changed = app.world().resource::<ChangedLast>();
    assert_eq!((changed.transforms, changed.velocities), (0, 0));
    let rests_at = position(&app, ball);

    steps(&mut app, 60);
    assert!(body(&app, ball).is_sleeping());
    assert_eq!(position(&app, ball), rests_at);
}

#[test]
fn req_phys_004_a_moving_body_whose_components_the_game_leaves_alone_moves_freely() {
    let mut app = app();
    let entity = ball(&mut app, Vec3::new(0.0, 100.0, 0.0));

    steps(&mut app, 60);

    // A second of free fall: a write of the old pose or velocity in any step would show.
    let fallen = 100.0 - position(&app, entity).y;
    assert!((4.7..5.2).contains(&fallen), "fell {fallen} m");
    assert!((velocity(&app, entity).y + 9.81).abs() < 0.1);
}
