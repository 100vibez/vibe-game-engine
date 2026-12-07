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
#[derive(Debug, Clone, Copy)]
pub struct Parent(pub Entity);
crate::component!(Parent);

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

/// Contains references to child entities.
///
/// For runtime use, stores ECS `Entity` handles.
/// For serialization, use `ChildrenIds` which stores persistent `EntityId`s.
#[derive(Debug, Clone, Default)]
pub struct Children(pub Vec<Entity>);
crate::component!(Children);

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
    /// Creates an empty children list
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Adds a child to the list
    pub fn push(&mut self, entity: Entity) {
        self.0.push(entity);
    }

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
    fn test_children_default() {
        let children = Children::default();
        assert!(children.is_empty());
        assert_eq!(children.len(), 0);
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
