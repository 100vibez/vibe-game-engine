//! Bodies and colliders follow the components of their entity (REQ-PHYS-011).
#![cfg(feature = "3d")]

mod common;

use common::*;
use glam::Vec3;
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

const PLACE: Vec3 = Vec3::new(5.0, 0.0, 0.0);

fn with_both(app: &mut App) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(PLACE),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ))
}

/// Every handle that the physics world gives for an entity exists in the library, and
/// names the entity back (criterion 7).
fn assert_handles_are_valid(app: &App, entity: Entity) {
    let physics = physics(app);
    if let Some(handle) = physics.body_handle(entity) {
        assert!(physics.bodies().get(handle).is_some());
        assert_eq!(physics.body_entity(handle), Some(entity));
    }
    if let Some(handle) = physics.collider_handle(entity) {
        assert!(physics.colliders().get(handle).is_some());
        assert_eq!(physics.collider_entity(handle), Some(entity));
    }
}

#[test]
fn req_phys_011_a_body_added_after_the_collider_gets_the_collider() {
    let mut app = app_without_gravity();
    let entity = app
        .world_mut()
        .spawn((Transform::from_position(PLACE), Collider::sphere(0.5)));
    steps(&mut app, 1);
    assert!(collider(&app, entity).parent().is_none());

    app.world_mut().insert(entity, RigidBodyType::Dynamic);
    steps(&mut app, 1);

    let body_handle = physics(&app).body_handle(entity);
    assert!(body_handle.is_some());
    assert_eq!(collider(&app, entity).parent(), body_handle);
    assert_eq!(body(&app, entity).colliders().len(), 1);
    assert!(collider_position(&app, entity).abs_diff_eq(PLACE, 1e-5));
    assert_eq!(counts(&app), (1, 1));
    assert_handles_are_valid(&app, entity);
}

#[test]
fn req_phys_011_a_collider_stays_where_it_is_when_its_body_is_removed() {
    let mut app = app_without_gravity();
    let entity = with_both(&mut app);
    steps(&mut app, 1);
    let old_body = physics(&app).body_handle(entity).expect("a body");
    let old_collider = physics(&app).collider_handle(entity);

    app.world_mut().remove::<RigidBodyType>(entity);
    steps(&mut app, 1);

    assert_eq!(physics(&app).body_handle(entity), None);
    assert_eq!(physics(&app).body_entity(old_body), None);
    assert_eq!(physics(&app).collider_handle(entity), old_collider);
    assert!(collider(&app, entity).parent().is_none());
    assert_eq!(counts(&app), (0, 1));
    assert_eq!(hit_from_above(&app, PLACE), Some(entity));
    assert_handles_are_valid(&app, entity);
}

#[test]
fn req_phys_011_a_body_that_returns_gets_the_collider_that_stayed() {
    let mut app = app_without_gravity();
    let entity = with_both(&mut app);
    steps(&mut app, 1);
    let old_body = physics(&app).body_handle(entity);
    app.world_mut().remove::<RigidBodyType>(entity);
    steps(&mut app, 1);

    app.world_mut().insert(entity, RigidBodyType::Dynamic);
    steps(&mut app, 1);

    let new_body = physics(&app).body_handle(entity);
    assert!(new_body.is_some());
    assert_ne!(new_body, old_body);
    assert_eq!(collider(&app, entity).parent(), new_body);
    assert_eq!(counts(&app), (1, 1));
    assert_handles_are_valid(&app, entity);
}

#[test]
fn req_phys_011_a_body_stays_when_its_collider_is_removed() {
    let mut app = app_without_gravity();
    let entity = with_both(&mut app);
    steps(&mut app, 1);
    let old_collider = physics(&app).collider_handle(entity).expect("a collider");

    app.world_mut().remove::<Collider>(entity);
    steps(&mut app, 1);

    assert_eq!(physics(&app).collider_handle(entity), None);
    assert_eq!(physics(&app).collider_entity(old_collider), None);
    assert!(body(&app, entity).colliders().is_empty());
    assert_eq!(counts(&app), (1, 0));
    assert_handles_are_valid(&app, entity);
}

#[test]
fn req_phys_011_a_despawned_entity_leaves_nothing_in_an_app_with_only_the_plugin() {
    // Criterion 8: the game adds no system of physics by hand.
    let mut app = App::new();
    app.add_plugin(PhysicsPlugin);
    let other = with_both(&mut app);
    steps(&mut app, 1);
    let before = counts(&app);

    let entity = with_both(&mut app);
    steps(&mut app, 1);
    let old_body = physics(&app).body_handle(entity).expect("a body");
    let old_collider = physics(&app).collider_handle(entity).expect("a collider");
    assert_ne!(counts(&app), before);

    app.world_mut().despawn(entity);
    steps(&mut app, 1);

    assert_eq!(counts(&app), before);
    assert_eq!(physics(&app).body_handle(entity), None);
    assert_eq!(physics(&app).collider_handle(entity), None);
    assert_eq!(physics(&app).body_entity(old_body), None);
    assert_eq!(physics(&app).collider_entity(old_collider), None);
    assert_handles_are_valid(&app, other);
}

#[test]
fn req_phys_011_components_taken_away_and_put_back_in_one_frame_give_one_of_each() {
    let mut app = app_without_gravity();
    let entity = with_both(&mut app);
    steps(&mut app, 1);

    let world = app.world_mut();
    world.remove::<(RigidBodyType, Collider)>(entity);
    world.insert(entity, (RigidBodyType::Dynamic, Collider::sphere(0.25)));
    steps(&mut app, 1);

    assert_eq!(counts(&app), (1, 1));
    assert_eq!(
        collider(&app, entity).parent(),
        physics(&app).body_handle(entity)
    );
    assert_handles_are_valid(&app, entity);
}
