//! The tests of `vibe-physics-2d` (REQ-PHYS-007): a body that falls onto a box, an app with
//! the bodies and the systems of both crates, and the criteria of REQ-PHYS-008 and
//! REQ-PHYS-012 with the 2D components. Also the character controller in 2D
//! (REQ-PHYS-030), the one-way colliders (REQ-PHYS-031) and the contacts that start with
//! force (REQ-PHYS-032).
//!
//! They are tests of the library, not of a folder `tests`, so that the test job of every pull
//! request runs them (`cargo nextest run --all-features --lib`).

mod character;
mod falling;
mod impacts;
mod invalid_shapes;
mod modifiers;
mod one_way;
#[cfg(feature = "same-on-every-machine")]
mod same_step;
mod segments;
mod storage_order;

use glam::Vec2;
use vibe_core::ecs::Entity;
use vibe_core::{App, Clock, CorePlugin, FixedTime};

use crate::advanced::rapier2d::prelude::RigidBody;
use crate::{PhysicsConfig, PhysicsPlugin, PhysicsPluginWithConfig, PhysicsWorld};

/// An app with 2D physics and the gravity of the default configuration.
fn app() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    app
}

/// An app with 2D physics in which nothing falls.
fn app_without_gravity() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    let config = PhysicsConfig::default().with_gravity(Vec2::ZERO);
    app.add_plugin(PhysicsPluginWithConfig::new(config));
    app
}

/// Runs frames that have one fixed step each.
fn steps(app: &mut App, count: u32) {
    let step = app.world().resource::<FixedTime>().step();
    for _ in 0..count {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
    }
}

fn physics(app: &App) -> &PhysicsWorld {
    app.world().resource::<PhysicsWorld>()
}

/// The body of an entity in the library.
fn body(app: &App, entity: Entity) -> &RigidBody {
    let physics = physics(app);
    let handle = physics.body_handle(entity).expect("the entity has a body");
    physics.bodies().get(handle).expect("the body exists")
}

/// Where the body of an entity is in the plane.
fn body_position(app: &App, entity: Entity) -> Vec2 {
    body(app, entity).position().translation
}

/// How many bodies and colliders the library holds.
fn counts(app: &App) -> (usize, usize) {
    let physics = physics(app);
    (physics.bodies().len(), physics.colliders().len())
}

/// The entity that a ray from 10 m over a point, straight down, hits first.
fn hit_from_above(app: &App, point: Vec2) -> Option<Entity> {
    let from = point + Vec2::Y * 10.0;
    let hit = physics(app).ray_cast(from, Vec2::NEG_Y, 100.0, true);
    hit.map(|hit| hit.entity)
}
