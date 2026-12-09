//! Colliders are made at the place of their entity in the world, and the pose that the
//! simulation writes back respects the parent of the entity (REQ-PHYS-005, REQ-PHYS-006).
#![cfg(feature = "3d")]

mod common;

use common::*;
use glam::{Quat, Vec3};
use vibe_core::components::Parent;
use vibe_core::ecs::{Entity, SystemOrder};
use vibe_core::{App, GlobalTransform, Phase, Transform};
use vibe_physics::prelude::*;

fn transform(app: &App, entity: Entity) -> Transform {
    let transform = app.world().get::<Transform>(entity);
    *transform.expect("the entity has a transform")
}

fn half_extents(app: &App, entity: Entity) -> Vec3 {
    let shape = collider(app, entity).shape().as_cuboid();
    let half = shape.expect("the shape is a box").half_extents;
    Vec3::new(half.x, half.y, half.z)
}

#[test]
fn req_phys_005_a_collider_without_a_body_is_where_its_entity_is() {
    let mut app = app();
    let place = Vec3::new(5.0, 0.0, 0.0);
    let entity = app
        .world_mut()
        .spawn((Transform::from_position(place), Collider::sphere(0.5)));

    steps(&mut app, 1);

    assert_eq!(hit_from_above(&app, place), Some(entity));
    assert_eq!(hit_from_above(&app, Vec3::ZERO), None);
}

#[test]
fn req_phys_005_a_body_and_a_collider_of_one_frame_are_attached_in_either_order() {
    fn attached(app: &mut App) -> bool {
        let entity = app.world_mut().spawn((
            Transform::from_xyz(1.0, 2.0, 3.0),
            RigidBodyType::Dynamic,
            Collider::sphere(0.5),
        ));
        steps(app, 1);
        let at = collider_position(app, entity);
        assert!(at.abs_diff_eq(Vec3::new(1.0, 2.0, 3.0), 1e-5), "{at}");
        collider(app, entity).parent() == physics(app).body_handle(entity)
    }

    let mut bodies_first = App::new();
    bodies_first.insert_resource(PhysicsWorld::new());
    bodies_first.add_system_in(
        Phase::FixedStep,
        (sync_new_bodies, sync_new_colliders).chain(),
    );
    assert!(attached(&mut bodies_first));

    let mut colliders_first = App::new();
    colliders_first.insert_resource(PhysicsWorld::new());
    colliders_first.add_system_in(
        Phase::FixedStep,
        (sync_new_colliders, sync_new_bodies).chain(),
    );
    assert!(attached(&mut colliders_first));
}

#[test]
fn req_phys_005_the_shape_has_the_scale_of_the_entity() {
    let mut app = app();
    let world = app.world_mut();
    let scaled = world.spawn((
        Transform::default().with_scale(Vec3::new(2.0, 1.0, 1.0)),
        Collider::cuboid(0.5, 0.5, 0.5),
    ));
    let with_body = world.spawn((
        Transform::from_xyz(20.0, 0.0, 0.0).with_scale(Vec3::splat(3.0)),
        RigidBodyType::Static,
        Collider::cuboid(0.5, 0.5, 0.5),
    ));
    let plain = world.spawn((
        Transform::from_xyz(40.0, 0.0, 0.0),
        Collider::cuboid(0.5, 0.5, 0.5),
    ));

    steps(&mut app, 1);

    assert_eq!(half_extents(&app, scaled), Vec3::new(1.0, 0.5, 0.5));
    assert_eq!(half_extents(&app, with_body), Vec3::splat(1.5));
    assert_eq!(half_extents(&app, plain), Vec3::splat(0.5));
}

#[test]
fn req_phys_005_a_sphere_with_a_different_scale_on_each_axis_keeps_its_size_on_each() {
    let mut app = app();
    let entity = app.world_mut().spawn((
        Transform::default().with_scale(Vec3::new(4.0, 1.0, 1.0)),
        Collider::sphere(0.5),
    ));

    steps(&mut app, 1);

    // 2 m wide on X, 0.5 m on Z.
    assert_eq!(hit_from_above(&app, Vec3::new(1.8, 0.0, 0.0)), Some(entity));
    assert_eq!(hit_from_above(&app, Vec3::new(0.0, 0.0, 0.7)), None);
}

#[test]
fn req_phys_005_a_collider_added_later_is_attached_to_the_body_that_is_there() {
    let mut app = app_without_gravity();
    let place = Vec3::new(0.0, 3.0, 0.0);
    let entity = app
        .world_mut()
        .spawn((Transform::from_position(place), RigidBodyType::Dynamic));
    steps(&mut app, 1);

    app.world_mut().insert(entity, Collider::sphere(0.5));
    steps(&mut app, 1);

    assert_eq!(
        collider(&app, entity).parent(),
        physics(&app).body_handle(entity)
    );
    assert!(collider_position(&app, entity).abs_diff_eq(place, 1e-5));
}

#[test]
fn req_phys_005_the_place_in_the_world_counts_for_an_entity_with_a_parent() {
    let mut app = app_without_gravity();
    let world = app.world_mut();
    let quarter_turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let parent = world.spawn(
        Transform::from_xyz(10.0, 0.0, 0.0)
            .with_rotation(quarter_turn)
            .with_scale(Vec3::splat(2.0)),
    );
    let only_collider = world.spawn((
        Transform::from_xyz(1.0, 0.0, 0.0),
        Parent(parent),
        Collider::cuboid(0.5, 0.5, 0.5),
    ));
    let with_body = world.spawn((
        Transform::from_xyz(0.0, 0.0, 1.0),
        Parent(parent),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5),
    ));

    // The first step runs before the frame has computed a world transform.
    steps(&mut app, 1);

    // A quarter turn about Y takes +X to -Z and +Z to +X.
    let at = collider_position(&app, only_collider);
    assert!(at.abs_diff_eq(Vec3::new(10.0, 0.0, -2.0), 1e-4), "{at}");
    assert!(half_extents(&app, only_collider).abs_diff_eq(Vec3::ONE, 1e-5));
    let at = body_position(&app, with_body);
    assert!(at.abs_diff_eq(Vec3::new(12.0, 0.0, 0.0), 1e-4), "{at}");
    assert!(half_extents(&app, with_body).abs_diff_eq(Vec3::ONE, 1e-5));
}

#[test]
fn req_phys_005_a_changed_collider_is_changed_in_place() {
    let mut app = app_without_gravity();
    let entity = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5),
    ));
    steps(&mut app, 1);
    let handle = physics(&app).collider_handle(entity);

    app.world_mut()
        .insert(entity, Collider::cuboid(1.0, 2.0, 3.0).sensor());
    steps(&mut app, 1);

    assert_eq!(physics(&app).collider_handle(entity), handle);
    assert_eq!(half_extents(&app, entity), Vec3::new(1.0, 2.0, 3.0));
    assert!(collider(&app, entity).is_sensor());
    assert_eq!(counts(&app), (1, 1));
}

#[test]
fn req_phys_006_a_body_under_a_parent_has_its_world_transform_where_the_body_is() {
    let mut app = app();
    let world = app.world_mut();
    let parent = world.spawn(Transform::from_xyz(10.0, 0.0, 0.0));
    let child = world.spawn((
        Transform::from_xyz(0.0, 50.0, 0.0),
        Parent(parent),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));

    steps(&mut app, 30);

    let fell_to = body_position(&app, child);
    assert!(fell_to.y < 49.5, "the body fell to {fell_to}");
    assert!((fell_to.x - 10.0).abs() < 1e-4);
    let global = app.world().get::<GlobalTransform>(child);
    let global = global.expect("a world transform").position();
    assert!(global.abs_diff_eq(fell_to, 1e-4), "{global} and {fell_to}");
    // Under the parent the entity only fell.
    let local = transform(&app, child).position;
    assert!(local.abs_diff_eq(Vec3::new(0.0, fell_to.y, 0.0), 1e-4));
}

#[test]
fn req_phys_006_a_body_under_a_turned_and_scaled_parent_is_where_the_body_is() {
    let mut app = app();
    let world = app.world_mut();
    let parent = world.spawn(
        Transform::from_xyz(10.0, 0.0, 0.0)
            .with_rotation(Quat::from_rotation_z(0.7))
            .with_scale(Vec3::splat(2.0)),
    );
    let child = world.spawn((
        Transform::from_xyz(1.0, 20.0, 0.0).with_scale(Vec3::splat(0.5)),
        Parent(parent),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));

    steps(&mut app, 30);

    let global = app.world().get::<GlobalTransform>(child);
    let global = global.expect("a world transform");
    let at = body_position(&app, child);
    assert!(global.position().abs_diff_eq(at, 1e-3));
    let turned = body(&app, child).rotation();
    let turned = Quat::from_xyzw(turned.i, turned.j, turned.k, turned.w);
    assert!(global.rotation().angle_between(turned) < 1e-3);
    // Criterion 3: the scale is the one the game gave.
    assert_eq!(transform(&app, child).scale, Vec3::splat(0.5));
}

#[test]
fn req_phys_006_a_body_under_a_body_that_moves_is_where_its_own_body_is() {
    let mut app = app();
    let world = app.world_mut();
    let parent = world.spawn((
        Transform::from_xyz(10.0, 100.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));
    let children: Vec<Entity> = (0..8)
        .map(|i| {
            world.spawn((
                Transform::from_xyz(3.0 * (i as f32 + 1.0), 0.0, 0.0),
                Parent(parent),
                RigidBodyType::Dynamic,
                Collider::sphere(0.5),
            ))
        })
        .collect();

    steps(&mut app, 30);

    // Whichever of the two the write-back visits first, each is where its body is.
    for child in children {
        let global = app.world().get::<GlobalTransform>(child);
        let global = global.expect("a world transform").position();
        let at = body_position(&app, child);
        assert!(global.abs_diff_eq(at, 1e-3), "{global} and {at}");
    }
}

#[test]
fn req_phys_006_a_body_without_a_parent_gets_the_pose_of_the_body_as_it_is() {
    let mut app = app();
    let entity = app.world_mut().spawn((
        Transform::from_xyz(1.0, 50.0, -2.0).with_scale(Vec3::new(1.0, 2.0, 3.0)),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));

    steps(&mut app, 30);

    let written = transform(&app, entity);
    assert_eq!(written.position, body_position(&app, entity));
    assert!(written.position.y < 49.5);
    assert_eq!(written.scale, Vec3::new(1.0, 2.0, 3.0));
}
