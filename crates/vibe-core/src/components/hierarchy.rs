use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use vibe_ecs::{Children, Parent};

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

/// Serializable children references using persistent `EntityIds`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChildrenIds(pub Vec<Uuid>);
crate::component!(ChildrenIds);
