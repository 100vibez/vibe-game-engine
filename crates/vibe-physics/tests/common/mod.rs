//! What the tests of physics share.
#![allow(dead_code)]

use glam::Vec3;
use vibe_core::ecs::Entity;
use vibe_core::{App, Clock, CorePlugin, FixedTime};
use vibe_physics::advanced::rapier3d::prelude::{Collider as LibraryCollider, RigidBody};
use vibe_physics::prelude::*;

/// An app with physics and the gravity of the default configuration.
pub fn app() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    app
}

/// An app with physics in which nothing falls.
pub fn app_without_gravity() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPluginWithConfig::new(
        PhysicsConfig::default().with_gravity(Vec3::ZERO),
    ));
    app
}

/// Runs frames that have one fixed step each.
pub fn steps(app: &mut App, count: u32) {
    let step = app.world().resource::<FixedTime>().step();
    for _ in 0..count {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
    }
}

pub fn physics(app: &App) -> &PhysicsWorld {
    app.world().resource::<PhysicsWorld>()
}

/// The body of an entity in the library.
pub fn body(app: &App, entity: Entity) -> &RigidBody {
    let physics = physics(app);
    let handle = physics.body_handle(entity).expect("the entity has a body");
    physics.bodies().get(handle).expect("the body exists")
}

/// The collider of an entity in the library.
pub fn collider(app: &App, entity: Entity) -> &LibraryCollider {
    let physics = physics(app);
    let handle = physics.collider_handle(entity);
    let handle = handle.expect("the entity has a collider");
    physics
        .colliders()
        .get(handle)
        .expect("the collider exists")
}

/// Where the collider of an entity is in the world.
pub fn collider_position(app: &App, entity: Entity) -> Vec3 {
    collider(app, entity).position().translation
}

/// Where the body of an entity is in the world.
pub fn body_position(app: &App, entity: Entity) -> Vec3 {
    body(app, entity).position().translation
}

/// The entity that a ray from 10 m over a point, straight down, hits first.
pub fn hit_from_above(app: &App, point: Vec3) -> Option<Entity> {
    let from = point + Vec3::Y * 10.0;
    let hit = physics(app).ray_cast(from, Vec3::NEG_Y, 100.0, true);
    hit.map(|hit| hit.entity)
}

/// How many bodies and colliders the library holds.
pub fn counts(app: &App) -> (usize, usize) {
    let physics = physics(app);
    (physics.bodies().len(), physics.colliders().len())
}

/// A collider at a place, with no body.
pub fn collider_at(app: &mut App, at: Vec3, collider: Collider) -> Entity {
    let transform = vibe_core::Transform::from_xyz(at.x, at.y, at.z);
    app.world_mut().spawn((transform, collider))
}
