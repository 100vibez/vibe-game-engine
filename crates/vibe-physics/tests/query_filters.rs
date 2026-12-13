//! A ray cast or a shape cast meets the colliders that its filter lets it meet
//! (REQ-PHYS-017).
#![cfg(feature = "3d")]

mod common;

use common::*;
use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::App;
use vibe_physics::prelude::*;

/// Where every ray and shape of these tests starts: straight over the colliders.
const FROM: Vec3 = Vec3::new(0.0, 10.0, 0.0);

/// A small box with no body at a height on the path of the queries.
fn box_at(app: &mut App, height: f32) -> Entity {
    let at = Vec3::new(0.0, height, 0.0);
    collider_at(app, at, Collider::cuboid(0.5, 0.5, 0.5))
}

/// What a ray straight down meets first.
fn ray(app: &App, filter: &QueryFilter) -> Option<Entity> {
    let hit = physics(app).ray_cast_filtered(FROM, Vec3::NEG_Y, 100.0, true, filter);
    hit.map(|hit| hit.entity)
}

/// What a sphere moved straight down touches first.
fn sphere(app: &App, filter: &QueryFilter) -> Option<Entity> {
    let ball = ColliderShape::sphere(0.25);
    let physics = physics(app);
    let hit = physics.shape_cast(&ball, FROM, Quat::IDENTITY, Vec3::NEG_Y, 100.0, filter);
    hit.map(|hit| hit.entity)
}

/// Both queries meet the same collider.
fn both(app: &App, filter: &QueryFilter) -> Option<Entity> {
    let first = ray(app, filter);
    assert_eq!(first, sphere(app, filter), "{filter:?}");
    first
}

#[test]
fn req_phys_017_a_mask_meets_only_the_colliders_in_its_groups() {
    let mut app = app_without_gravity();
    let near = box_at(&mut app, 4.0);
    let middle = box_at(&mut app, 2.0);
    let far = box_at(&mut app, 0.0);
    app.world_mut().insert(near, CollisionGroups::new(0b001, 0));
    app.world_mut()
        .insert(middle, CollisionGroups::new(0b110, u32::MAX));
    steps(&mut app, 1);

    // No mask: the groups do not count, and a collider in no group that lets nothing in
    // is met too (REQ-PHYS-009, criterion 8).
    assert_eq!(both(&app, &QueryFilter::new()), Some(near));
    assert_eq!(both(&app, &QueryFilter::new().with_mask(0b001)), Some(near));
    // One bit in common is enough.
    assert_eq!(
        both(&app, &QueryFilter::new().with_mask(0b010)),
        Some(middle)
    );
    // The far box has no `CollisionGroups`, so it is in every group.
    let only_far = QueryFilter::new().with_mask(1 << 31);
    assert_eq!(both(&app, &only_far), Some(far));
    assert_eq!(both(&app, &QueryFilter::new().with_mask(0)), None);
}

#[test]
fn req_phys_017_the_colliders_of_excluded_entities_are_passed_through() {
    let mut app = app_without_gravity();
    let player = box_at(&mut app, 4.0);
    let crate_ = box_at(&mut app, 2.0);
    let ground = box_at(&mut app, 0.0);
    let gone = app.world_mut().spawn_empty();
    steps(&mut app, 1);

    assert_eq!(
        both(&app, &QueryFilter::new().excluding(player)),
        Some(crate_)
    );
    let two = QueryFilter::new().excluding(player).excluding(crate_);
    assert_eq!(both(&app, &two), Some(ground));
    let all = two.clone().excluding(ground);
    assert_eq!(both(&app, &all), None);
    // An entity without a collider changes nothing.
    assert_eq!(
        both(&app, &QueryFilter::new().excluding(gone)),
        Some(player)
    );
}

#[test]
fn req_phys_017_sensors_are_met_unless_the_filter_skips_them() {
    let mut app = app_without_gravity();
    let trigger = collider_at(
        &mut app,
        Vec3::new(0.0, 4.0, 0.0),
        Collider::cuboid(0.5, 0.5, 0.5).sensor(),
    );
    let ground = box_at(&mut app, 0.0);
    steps(&mut app, 1);

    assert_eq!(both(&app, &QueryFilter::new()), Some(trigger));
    let solid = QueryFilter::new().without_sensors();
    assert_eq!(both(&app, &solid), Some(ground));
    assert_eq!(
        hit_from_above(&app, Vec3::new(0.0, 4.0, 0.0)),
        Some(trigger)
    );
}

#[test]
fn req_phys_017_the_filters_add_up() {
    let mut app = app_without_gravity();
    let trigger = collider_at(
        &mut app,
        Vec3::new(0.0, 6.0, 0.0),
        Collider::cuboid(0.5, 0.5, 0.5).sensor(),
    );
    let player = box_at(&mut app, 4.0);
    let other_group = box_at(&mut app, 2.0);
    let ground = box_at(&mut app, 0.0);
    app.world_mut()
        .insert(other_group, CollisionGroups::new(0b10, u32::MAX));
    app.world_mut()
        .insert(ground, CollisionGroups::new(0b01, u32::MAX));
    steps(&mut app, 1);

    let filter = QueryFilter::new()
        .with_mask(0b01)
        .excluding(player)
        .without_sensors();
    assert_eq!(both(&app, &filter), Some(ground));
    assert_ne!(both(&app, &QueryFilter::new()), Some(ground));
    assert_eq!(both(&app, &QueryFilter::new()), Some(trigger));
}
