//! The entity of each id of the scenes of a world.

use std::collections::HashMap;
use uuid::Uuid;
use vibe_core::ecs::Entity;

/// Maps persistent entity IDs to runtime ECS entities.
///
/// A world has one such map as a resource, for the entities of all its scenes
/// (REQ-SCENE-023). The spawner adds the entities of a spawn to it, and takes them out when
/// the spawn is removed.
#[derive(Clone, Default, Debug)]
pub struct EntityIdMap {
    /// Maps persistent UUIDs to runtime Entity handles.
    id_to_entity: HashMap<Uuid, Entity>,
    /// Maps runtime Entity handles to persistent UUIDs.
    entity_to_id: HashMap<Entity, Uuid>,
}
vibe_core::resource!(EntityIdMap);

impl EntityIdMap {
    /// Creates a new empty entity ID map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a mapping between a UUID and an Entity.
    pub fn insert(&mut self, id: Uuid, entity: Entity) {
        self.id_to_entity.insert(id, entity);
        self.entity_to_id.insert(entity, id);
    }

    /// Gets the Entity for a UUID.
    #[must_use]
    pub fn get_entity(&self, id: Uuid) -> Option<Entity> {
        self.id_to_entity.get(&id).copied()
    }

    /// Gets the UUID for an Entity.
    #[must_use]
    pub fn get_id(&self, entity: Entity) -> Option<Uuid> {
        self.entity_to_id.get(&entity).copied()
    }

    /// Removes a mapping by UUID.
    pub fn remove_by_id(&mut self, id: Uuid) -> Option<Entity> {
        if let Some(entity) = self.id_to_entity.remove(&id) {
            self.entity_to_id.remove(&entity);
            Some(entity)
        } else {
            None
        }
    }

    /// Removes a mapping by Entity.
    pub fn remove_by_entity(&mut self, entity: Entity) -> Option<Uuid> {
        if let Some(id) = self.entity_to_id.remove(&entity) {
            self.id_to_entity.remove(&id);
            Some(id)
        } else {
            None
        }
    }

    /// Adds the mappings of another map. A mapping of this map with the same id or the
    /// same entity is replaced.
    pub fn extend(&mut self, other: EntityIdMap) {
        for (id, entity) in other.id_to_entity {
            self.remove_by_id(id);
            self.remove_by_entity(entity);
            self.insert(id, entity);
        }
    }

    /// Clears all mappings.
    pub fn clear(&mut self) {
        self.id_to_entity.clear();
        self.entity_to_id.clear();
    }

    /// Every id with its entity, in no order.
    pub fn iter(&self) -> impl Iterator<Item = (Uuid, Entity)> + '_ {
        self.id_to_entity.iter().map(|(id, entity)| (*id, *entity))
    }

    /// Returns the number of mappings.
    #[must_use]
    pub fn len(&self) -> usize {
        self.id_to_entity.len()
    }

    /// Returns true if there are no mappings.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.id_to_entity.is_empty()
    }
}
