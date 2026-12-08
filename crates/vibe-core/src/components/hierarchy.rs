use crate::ecs::Entity;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Persistent entity identifier that survives save/load cycles.
///
/// Unlike `Entity`, which is a runtime handle that changes between runs,
/// `EntityId` provides a stable UUID that can be serialized and used to reference
/// entities across sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityId(pub Uuid);
crate::component!(EntityId);

impl EntityId {
    /// Creates a new random entity ID.
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    /// Creates an entity ID from an existing UUID.
    #[must_use]
    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    /// Gets the underlying UUID.
    #[must_use]
    pub fn uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for EntityId {
    fn default() -> Self {
        Self::new()
    }
}

/// Marks an entity as having a parent.
///
/// For runtime use, stores the ECS `Entity` handle.
/// For serialization, use `ParentId` which stores the persistent `EntityId`.
///
/// The engine keeps the [`Children`] of the parent in agreement with this component,
/// whichever way it is written: put with other components, put later, changed or removed.
/// `World::set_parent` and `Commands::set_parent` also refuse a parent that is under the
/// entity.
#[derive(Debug, Clone, Copy)]
pub struct Parent(pub Entity);

/// Serializable parent reference using persistent `EntityId`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ParentId(pub Option<Uuid>);
crate::component!(ParentId);

impl ParentId {
    /// Creates a new parent reference.
    #[must_use]
    pub fn new(parent: Option<Uuid>) -> Self {
        Self(parent)
    }

    /// Creates a root entity (no parent).
    #[must_use]
    pub fn root() -> Self {
        Self(None)
    }

    /// Gets the parent UUID if present.
    #[must_use]
    pub fn get(&self) -> Option<Uuid> {
        self.0
    }

    /// Returns true if this entity has no parent.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.0.is_none()
    }
}

impl Default for ParentId {
    fn default() -> Self {
        Self::root()
    }
}

/// The entities that have this entity as their [`Parent`].
///
/// The engine writes this component; a game reads it. To change the hierarchy, change the
/// `Parent` of the child. A list that is removed from an entity that still has children is
/// put back.
/// For serialization, use `ChildrenIds` which stores persistent `EntityId`s.
#[derive(Debug)]
pub struct Children(pub(crate) Vec<Entity>);

/// Serializable children references using persistent `EntityIds`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChildrenIds(pub Vec<Uuid>);
crate::component!(ChildrenIds);

impl Parent {
    /// Creates a new parent relationship
    #[must_use]
    pub fn new(entity: Entity) -> Self {
        Self(entity)
    }

    /// Get the parent entity
    #[must_use]
    pub fn get(&self) -> Entity {
        self.0
    }
}

impl Children {
    /// Iterate over child entities
    pub fn iter(&self) -> impl Iterator<Item = &Entity> {
        self.0.iter()
    }

    /// Get the number of children
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Check if there are no children
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parent_get() {
        let entity = crate::ecs::World::new().spawn_empty();
        let parent = Parent(entity);
        assert_eq!(parent.get(), entity);
    }

    #[test]
    fn test_children_iter() {
        let mut world = crate::ecs::World::new();
        let e1 = world.spawn_empty();
        let e2 = world.spawn_empty();
        let children = Children(vec![e1, e2]);

        let collected: Vec<_> = children.iter().copied().collect();
        assert_eq!(collected, vec![e1, e2]);
        assert_eq!(children.len(), 2);
        assert!(!children.is_empty());
    }
}
