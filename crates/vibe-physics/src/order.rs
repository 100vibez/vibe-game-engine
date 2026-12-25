//! The order in which the systems write to the library (REQ-PHYS-035, issue #1347).
//!
//! A query gives the entities in the order in which the ECS keeps them. That order changes
//! when a component is added to an entity or taken from it, also a component of which the
//! physics knows nothing: the entity moves to another table. The library answers to the
//! order in which it is written to. The bodies and colliders get their numbers in the order
//! of their creation, the numbers decide the order of the contacts of a pair, and that
//! order decides the last digits of a step and which of two equal contacts is the first.
//!
//! So a system that writes to the library does it in the order of [`Entity`], which the
//! game decides when it makes its entities, and not in the order of a query.

use vibe_core::ecs::Entity;

/// What a query found, in the order of the entities.
pub(crate) fn by_entity<T>(found: impl Iterator<Item = T>, entity: fn(&T) -> Entity) -> Vec<T> {
    let mut found: Vec<T> = found.collect();
    found.sort_by_key(entity);
    found
}
