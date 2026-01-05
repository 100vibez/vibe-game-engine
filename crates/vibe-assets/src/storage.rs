//! Asset storage for managing loaded assets.

use crate::handle::{AssetId, Handle};
use crate::load_state::LoadState;
use bevy_ecs::system::Resource;
use std::collections::HashMap;

/// A resource for storing and managing assets of type T.
///
/// `Assets<T>` provides a central storage location for assets, tracking both
/// the asset data itself and the loading state of each asset.
#[derive(Resource)]
pub struct Assets<T> {
    assets: HashMap<AssetId, T>,
    load_states: HashMap<AssetId, LoadState>,
}

impl<T> Assets<T> {
    /// Creates a new empty asset storage.
    #[must_use]
    pub fn new() -> Self {
        Self {
            assets: HashMap::new(),
            load_states: HashMap::new(),
        }
    }

    /// Adds an asset to storage and returns a handle to it.
    ///
    /// The asset's load state is automatically set to `Loaded`.
    pub fn add(&mut self, asset: T) -> Handle<T> {
        let id = AssetId::generate();
        self.assets.insert(id, asset);
        self.load_states.insert(id, LoadState::Loaded);
        Handle::new(id)
    }

    /// Gets a reference to an asset by its handle.
    #[must_use]
    pub fn get(&self, handle: &Handle<T>) -> Option<&T> {
        self.assets.get(&handle.id())
    }

    /// Gets a mutable reference to an asset by its handle.
    pub fn get_mut(&mut self, handle: &Handle<T>) -> Option<&mut T> {
        self.assets.get_mut(&handle.id())
    }

    /// Removes an asset from storage and returns it.
    ///
    /// Also removes the associated load state.
    pub fn remove(&mut self, handle: &Handle<T>) -> Option<T> {
        self.load_states.remove(&handle.id());
        self.assets.remove(&handle.id())
    }

    /// Gets the loading state of an asset.
    ///
    /// Returns `NotLoaded` if the asset is not in storage.
    #[must_use]
    pub fn load_state(&self, handle: &Handle<T>) -> LoadState {
        self.load_states
            .get(&handle.id())
            .cloned()
            .unwrap_or(LoadState::NotLoaded)
    }

    /// Sets the loading state of an asset.
    pub fn set_load_state(&mut self, handle: &Handle<T>, state: LoadState) {
        self.load_states.insert(handle.id(), state);
    }

    /// Returns an iterator over all assets.
    pub fn iter(&self) -> impl Iterator<Item = (&AssetId, &T)> {
        self.assets.iter()
    }

    /// Returns the number of assets in storage.
    #[must_use]
    pub fn len(&self) -> usize {
        self.assets.len()
    }

    /// Returns true if there are no assets in storage.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    /// Clears all assets and their load states from storage.
    pub fn clear(&mut self) {
        self.assets.clear();
        self.load_states.clear();
    }

    /// Returns true if the storage contains an asset with the given handle.
    #[must_use]
    pub fn contains(&self, handle: &Handle<T>) -> bool {
        self.assets.contains_key(&handle.id())
    }
}

impl<T> Default for Assets<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_new() {
        let assets: Assets<String> = Assets::new();
        assert_eq!(assets.len(), 0);
        assert!(assets.is_empty());
    }

    #[test]
    fn assets_default() {
        let assets: Assets<String> = Assets::default();
        assert_eq!(assets.len(), 0);
        assert!(assets.is_empty());
    }

    #[test]
    fn assets_add() {
        let mut assets = Assets::new();
        let handle = assets.add("test".to_string());
        assert_eq!(assets.len(), 1);
        assert!(!assets.is_empty());
        assert_eq!(assets.get(&handle), Some(&"test".to_string()));
        assert_eq!(assets.load_state(&handle), LoadState::Loaded);
    }

    #[test]
    fn assets_get() {
        let mut assets = Assets::new();
        let handle = assets.add(42);
        assert_eq!(assets.get(&handle), Some(&42));

        let other_handle = Handle::new(AssetId::generate());
        assert_eq!(assets.get(&other_handle), None);
    }

    #[test]
    fn assets_get_mut() {
        let mut assets = Assets::new();
        let handle = assets.add(42);

        if let Some(value) = assets.get_mut(&handle) {
            *value = 100;
        }

        assert_eq!(assets.get(&handle), Some(&100));
    }

    #[test]
    fn assets_remove() {
        let mut assets = Assets::new();
        let handle = assets.add("test".to_string());
        assert_eq!(assets.len(), 1);

        let removed = assets.remove(&handle);
        assert_eq!(removed, Some("test".to_string()));
        assert_eq!(assets.len(), 0);
        assert!(assets.is_empty());
        assert_eq!(assets.get(&handle), None);
        assert_eq!(assets.load_state(&handle), LoadState::NotLoaded);
    }

    #[test]
    fn assets_load_state() {
        let mut assets = Assets::new();
        let handle = assets.add("test".to_string());

        assert_eq!(assets.load_state(&handle), LoadState::Loaded);

        assets.set_load_state(&handle, LoadState::Loading);
        assert_eq!(assets.load_state(&handle), LoadState::Loading);

        assets.set_load_state(&handle, LoadState::Failed("error".to_string()));
        assert_eq!(
            assets.load_state(&handle),
            LoadState::Failed("error".to_string())
        );

        let other_handle = Handle::new(AssetId::generate());
        assert_eq!(assets.load_state(&other_handle), LoadState::NotLoaded);
    }

    #[test]
    fn assets_set_load_state() {
        let mut assets: Assets<String> = Assets::new();
        let handle = Handle::new(AssetId::generate());

        assets.set_load_state(&handle, LoadState::Loading);
        assert_eq!(assets.load_state(&handle), LoadState::Loading);
    }

    #[test]
    fn assets_iter() {
        let mut assets = Assets::new();
        let handle1 = assets.add(1);
        let handle2 = assets.add(2);
        let handle3 = assets.add(3);

        let mut values: Vec<i32> = assets.iter().map(|(_, v)| *v).collect();
        values.sort();
        assert_eq!(values, vec![1, 2, 3]);

        let ids: Vec<AssetId> = assets.iter().map(|(id, _)| *id).collect();
        assert!(ids.contains(&handle1.id()));
        assert!(ids.contains(&handle2.id()));
        assert!(ids.contains(&handle3.id()));
    }

    #[test]
    fn assets_len() {
        let mut assets = Assets::new();
        assert_eq!(assets.len(), 0);

        assets.add("a".to_string());
        assert_eq!(assets.len(), 1);

        assets.add("b".to_string());
        assert_eq!(assets.len(), 2);
    }

    #[test]
    fn assets_is_empty() {
        let mut assets = Assets::new();
        assert!(assets.is_empty());

        let handle = assets.add("test".to_string());
        assert!(!assets.is_empty());

        assets.remove(&handle);
        assert!(assets.is_empty());
    }

    #[test]
    fn assets_clear() {
        let mut assets = Assets::new();
        let handle1 = assets.add(1);
        let handle2 = assets.add(2);

        assets.set_load_state(&handle1, LoadState::Loading);

        assert_eq!(assets.len(), 2);
        assets.clear();
        assert_eq!(assets.len(), 0);
        assert!(assets.is_empty());
        assert_eq!(assets.load_state(&handle1), LoadState::NotLoaded);
        assert_eq!(assets.load_state(&handle2), LoadState::NotLoaded);
    }

    #[test]
    fn assets_contains() {
        let mut assets = Assets::new();
        let handle = assets.add("test".to_string());
        let other_handle = Handle::new(AssetId::generate());

        assert!(assets.contains(&handle));
        assert!(!assets.contains(&other_handle));

        assets.remove(&handle);
        assert!(!assets.contains(&handle));
    }

    #[test]
    fn assets_multiple_types() {
        let mut string_assets = Assets::new();
        let mut int_assets = Assets::new();

        let string_handle = string_assets.add("test".to_string());
        let int_handle = int_assets.add(42);

        assert_eq!(string_assets.get(&string_handle), Some(&"test".to_string()));
        assert_eq!(int_assets.get(&int_handle), Some(&42));
    }
}
