//! The components of the physics in 2D in a scene, with the feature `physics-2d`
//! (REQ-PHYS-007, `docs/decisions/ADR-0112-physics-in-2d-in-scene-files.md`).
//!
//! The types of `vibe-physics-2d` have the names of those of `vibe-physics`. A scene names
//! each by the name of the 3D component with `2d` at the end, so that one registry has both.

use glam::Vec2;
use vibe_physics_2d::{
    Ccd, CharacterController, Collider, ColliderShape, CollisionGroups, Damping, ExternalForce,
    GravityScale, LockedAxes, OneWay, PassOneWay, RigidBodyType, Velocity,
};
use vibe_scene::{AxisBox, ComponentRegistry, ComponentType, Extent};

use crate::tile_colliders::TileColliders;

#[cfg(test)]
mod tests;

/// Registers the components of the physics in 2D of `vibe-physics-2d`, and
/// [`TileColliders`], under the names that a scene file gives them. A [`Game`](crate::Game)
/// has them with [`Game::register_physics_2d`](crate::Game::register_physics_2d); a program
/// that spawns scenes without `Game` calls this on the registry of
/// [`component_registry`](crate::component_registry).
///
/// The types have the names of the types of `vibe-physics`, so a scene names each with `2d`
/// at the end (`docs/decisions/ADR-0112-physics-in-2d-in-scene-files.md`):
///
/// | Name in a scene | Type |
/// |---|---|
/// | `RigidBody2d` | `vibe_physics_2d::RigidBodyType` |
/// | `Collider2d` | `vibe_physics_2d::Collider`; a field that is left out takes its default |
/// | `CharacterController2d`, `Velocity2d`, `Damping2d`, `LockedAxes2d`, `CollisionGroups2d`, `ExternalForce2d` | The type of `vibe_physics_2d` without `2d`; a field that is left out takes its default |
/// | `GravityScale2d` | `vibe_physics_2d::GravityScale`, written as a number |
/// | `Ccd2d` | `vibe_physics_2d::Ccd`, `"Disabled"` or `"Enabled"` |
/// | `OneWay` | `vibe_physics_2d::OneWay`; a field that is left out takes its default |
/// | `PassOneWay` | `vibe_physics_2d::PassOneWay`, written `{}` |
/// | `TileColliders` | [`TileColliders`]; a field that is left out takes its default |
///
/// `OneWay`, `PassOneWay` and `TileColliders` have no 3D type, and keep their names.
///
/// A `Collider2d` adds the rectangle of its shape to the box of its entity, with no depth.
///
/// ```
/// use vibe_engine::{component_registry, register_physics_2d};
///
/// let mut registry = component_registry();
/// register_physics_2d(&mut registry);
/// assert!(registry.component_types().get("Collider2d").is_some());
/// ```
pub fn register_physics_2d(registry: &mut ComponentRegistry) {
    // Written as a word or a number, so the data cannot leave a field out. Described, so
    // that the editor offers them.
    registry.register::<RigidBodyType>("RigidBody2d");
    registry.describe(ComponentType::of::<RigidBodyType>("RigidBody2d"));
    registry.register::<GravityScale>("GravityScale2d");
    registry.describe(ComponentType::of::<GravityScale>("GravityScale2d"));
    registry.register::<Ccd>("Ccd2d");
    registry.describe(ComponentType::of::<Ccd>("Ccd2d"));
    registry.register_with_defaults::<Collider>("Collider2d");
    let collider = ComponentType::of::<Collider>("Collider2d");
    registry.describe(super::impacts(collider));
    registry.extent::<Collider>(extent_of_collider);
    registry.register_with_defaults::<CharacterController>("CharacterController2d");
    registry.register_with_defaults::<Velocity>("Velocity2d");
    registry.register_with_defaults::<Damping>("Damping2d");
    registry.register_with_defaults::<LockedAxes>("LockedAxes2d");
    registry.register_with_defaults::<CollisionGroups>("CollisionGroups2d");
    registry.register_with_defaults::<ExternalForce>("ExternalForce2d");
    registry.register_with_defaults::<OneWay>("OneWay");
    registry.register_with_defaults::<PassOneWay>("PassOneWay");
    registry.register_with_defaults::<TileColliders>("TileColliders");
}

/// What a 2D collider adds to the box of its entity: the rectangle of its shape in the plane
/// of the entity, with no depth. It moves, turns and scales with the entity, as the collider
/// does.
fn extent_of_collider(collider: &Collider) -> Option<Extent> {
    let flat = |corner: Vec2| AxisBox {
        min: (-corner).extend(0.0),
        max: corner.extend(0.0),
    };
    let around = |points: &mut dyn Iterator<Item = Vec2>| {
        AxisBox::around(points.map(|point| point.extend(0.0)))
    };
    let found = match &collider.shape {
        ColliderShape::Box { half_extents } => Some(flat(*half_extents)),
        ColliderShape::Circle { radius } => Some(flat(Vec2::splat(*radius))),
        ColliderShape::Capsule {
            half_height,
            radius,
        } => Some(flat(Vec2::new(*radius, half_height + radius))),
        ColliderShape::ConvexPolygon { points } => around(&mut points.iter().copied()),
        ColliderShape::Segment { a, b } => around(&mut [*a, *b].into_iter()),
        ColliderShape::Segments { segments } => around(&mut segments.iter().flatten().copied()),
        ColliderShape::Triangle { a, b, c } => around(&mut [*a, *b, *c].into_iter()),
    };
    found.map(Extent::Local)
}
