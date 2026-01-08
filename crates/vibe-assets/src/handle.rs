//! Asset handle types for referencing loaded assets.

use crate::guid::AssetGuid;
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// A unique identifier for an asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetId(u64);

impl AssetId {
    /// Creates a new asset ID from a u64.
    #[must_use]
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    /// Gets the raw ID value.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.0
    }

    /// Creates an `AssetId` from an `AssetGuid`.
    ///
    /// This uses xxhash64 to convert the 128-bit GUID to a 64-bit ID.
    /// The same GUID will always produce the same `AssetId`.
    #[must_use]
    pub fn from_guid(guid: &AssetGuid) -> Self {
        use xxhash_rust::xxh64::xxh64;
        Self(xxh64(guid.as_bytes(), 0))
    }
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl AssetId {
    /// Generates a new unique asset ID.
    pub fn generate() -> Self {
        Self(NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

/// A typed handle that references an asset by ID.
///
/// Handles are lightweight references to assets stored in `Assets<T>`.
/// They can be cloned cheaply and used to access assets from storage.
#[derive(Debug)]
pub struct Handle<T> {
    id: AssetId,
    _phantom: PhantomData<T>,
}

impl<T> Handle<T> {
    /// Creates a new handle with the given asset ID.
    #[must_use]
    pub fn new(id: AssetId) -> Self {
        Self {
            id,
            _phantom: PhantomData,
        }
    }

    /// Gets the asset ID of this handle.
    #[must_use]
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// Returns whether this is a weak handle.
    ///
    /// Currently all handles are strong references.
    /// This method is provided for future weak reference support.
    #[must_use]
    pub fn is_weak(&self) -> bool {
        false
    }

    /// Converts this handle to an untyped handle.
    #[must_use]
    pub fn untyped(&self) -> HandleUntyped {
        HandleUntyped { id: self.id }
    }
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            _phantom: PhantomData,
        }
    }
}

impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for Handle<T> {}

impl<T> Hash for Handle<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

/// An untyped handle for dynamic asset use.
///
/// This handle can reference any asset type, useful for systems that
/// need to work with assets generically without knowing their concrete type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HandleUntyped {
    id: AssetId,
}

impl HandleUntyped {
    /// Creates a new untyped handle with the given asset ID.
    #[must_use]
    pub fn new(id: AssetId) -> Self {
        Self { id }
    }

    /// Gets the asset ID of this handle.
    #[must_use]
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// Converts this untyped handle to a typed handle.
    ///
    /// Note: This does not perform any type checking. The caller must ensure
    /// the handle actually references an asset of type T.
    #[must_use]
    pub fn typed<T>(self) -> Handle<T> {
        Handle::new(self.id)
    }
}

impl<T> From<Handle<T>> for HandleUntyped {
    fn from(handle: Handle<T>) -> Self {
        handle.untyped()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_id_generation() {
        let id1 = AssetId::generate();
        let id2 = AssetId::generate();
        assert_ne!(id1, id2);
        assert_eq!(id1, id1);
    }

    #[test]
    fn asset_id_new() {
        let id = AssetId::new(42);
        assert_eq!(id.id(), 42);
    }

    #[test]
    fn handle_creation() {
        let id = AssetId::generate();
        let handle: Handle<String> = Handle::new(id);
        assert_eq!(handle.id(), id);
        assert!(!handle.is_weak());
    }

    #[test]
    fn handle_clone() {
        let id = AssetId::generate();
        let handle1: Handle<String> = Handle::new(id);
        let handle2 = handle1.clone();
        assert_eq!(handle1, handle2);
        assert_eq!(handle1.id(), handle2.id());
    }

    #[test]
    fn handle_equality() {
        let id1 = AssetId::generate();
        let id2 = AssetId::generate();
        let handle1: Handle<String> = Handle::new(id1);
        let handle2: Handle<String> = Handle::new(id1);
        let handle3: Handle<String> = Handle::new(id2);

        assert_eq!(handle1, handle2);
        assert_ne!(handle1, handle3);
    }

    #[test]
    fn handle_hash() {
        use std::collections::HashMap;

        let id = AssetId::generate();
        let handle: Handle<String> = Handle::new(id);
        let mut map = HashMap::new();
        map.insert(handle.clone(), "test");
        assert_eq!(map.get(&handle), Some(&"test"));
    }

    #[test]
    fn handle_to_untyped() {
        let id = AssetId::generate();
        let handle: Handle<String> = Handle::new(id);
        let untyped = handle.untyped();
        assert_eq!(untyped.id(), id);
    }

    #[test]
    fn handle_untyped_creation() {
        let id = AssetId::generate();
        let untyped = HandleUntyped::new(id);
        assert_eq!(untyped.id(), id);
    }

    #[test]
    fn handle_untyped_to_typed() {
        let id = AssetId::generate();
        let untyped = HandleUntyped::new(id);
        let typed: Handle<String> = untyped.typed();
        assert_eq!(typed.id(), id);
    }

    #[test]
    fn handle_into_untyped() {
        let id = AssetId::generate();
        let handle: Handle<String> = Handle::new(id);
        let untyped: HandleUntyped = handle.into();
        assert_eq!(untyped.id(), id);
    }

    #[test]
    fn handle_debug() {
        let id = AssetId::new(42);
        let handle: Handle<String> = Handle::new(id);
        let debug_str = format!("{handle:?}");
        assert!(debug_str.contains("Handle"));
    }

    #[test]
    fn asset_id_from_guid() {
        use crate::guid::AssetGuid;

        let guid = AssetGuid::from_bytes([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
        let id1 = AssetId::from_guid(&guid);
        let id2 = AssetId::from_guid(&guid);

        // Same GUID should produce same ID
        assert_eq!(id1, id2);

        // Different GUID should produce different ID
        let other_guid =
            AssetGuid::from_bytes([16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
        let other_id = AssetId::from_guid(&other_guid);
        assert_ne!(id1, other_id);
    }

    #[test]
    fn asset_id_from_guid_deterministic() {
        use crate::guid::AssetGuid;

        // Specific GUID should always produce same ID (deterministic)
        let guid =
            AssetGuid::from_bytes([0xDE, 0xAD, 0xBE, 0xEF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let id = AssetId::from_guid(&guid);
        // The exact value depends on xxhash, but it should be consistent
        assert_ne!(id.id(), 0);
    }
}
