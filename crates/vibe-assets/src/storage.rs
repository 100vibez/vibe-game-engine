//! Asset storage for managing loaded assets.

use crate::handle::{AssetId, Handle};
use crate::load_state::LoadState;
use std::collections::HashMap;
use std::sync::Arc;

/// A resource for storing and managing assets of type T.
///
/// `Assets<T>` provides a central storage location for assets, tracking both
/// the asset data itself and the loading state of each asset.
///
/// An asset has data exactly while its state is `Loaded`. The data is shared:
/// [`Assets::share`] gives it to a thread without a copy, and a change through
/// [`Assets::get_mut`] leaves what a thread holds as it was.
/// The storage remembers which
/// assets changed their state, until [`Assets::take_changes`] asks.
pub struct Assets<T> {
    assets: HashMap<AssetId, Arc<T>>,
    load_states: HashMap<AssetId, LoadState>,
    /// The assets whose state changed since the last call of `take_changes`.
    changed: Vec<AssetId>,
}
vibe_core::resource!(<T> Assets<T>);

impl<T> Assets<T> {
    /// Creates a new empty asset storage.
    pub fn new() -> Self {
        Self {
            assets: HashMap::new(),
            load_states: HashMap::new(),
            changed: Vec::new(),
        }
    }

    /// Adds an asset to storage and returns a handle to it.
    ///
    /// The asset's load state is automatically set to `Loaded`.
    pub fn add(&mut self, asset: T) -> Handle<T> {
        self.insert_with_id(AssetId::generate(), asset)
    }

    /// Inserts an asset with a specific ID and returns a handle to it.
    ///
    /// This is useful when loading assets from a pack file where the ID
    /// is derived from the asset's GUID.
    ///
    /// The asset's load state is automatically set to `Loaded`.
    pub fn insert_with_id(&mut self, id: AssetId, asset: T) -> Handle<T> {
        self.assets.insert(id, Arc::new(asset));
        self.load_states.insert(id, LoadState::Loaded);
        self.changed.push(id);
        Handle::new(id)
    }

    /// Gets an asset by its ID directly (without a handle).
    pub fn get_by_id(&self, id: AssetId) -> Option<&T> {
        self.assets.get(&id).map(Arc::as_ref)
    }

    /// The data of an asset, to keep or to give to a thread. Nothing is copied.
    pub fn share(&self, id: AssetId) -> Option<Arc<T>> {
        self.assets.get(&id).cloned()
    }

    /// Checks if an asset with the given ID exists.
    pub fn contains_id(&self, id: AssetId) -> bool {
        self.assets.contains_key(&id)
    }

    /// Gets a reference to an asset by its handle.
    pub fn get(&self, handle: &Handle<T>) -> Option<&T> {
        self.get_by_id(handle.id())
    }

    /// Gets the loading state of an asset.
    ///
    /// Returns `NotLoaded` if the asset is not in storage.
    pub fn load_state(&self, handle: &Handle<T>) -> LoadState {
        self.load_states
            .get(&handle.id())
            .cloned()
            .unwrap_or(LoadState::NotLoaded)
    }

    /// Sets the loading state of an asset.
    ///
    /// Any state but `Loaded` removes the data of the asset. To make an asset loaded, give
    /// its data to [`Assets::insert_with_id`].
    pub fn set_load_state(&mut self, handle: &Handle<T>, state: LoadState) {
        if self.load_state(handle) == state {
            return;
        }
        if !state.is_loaded() {
            self.assets.remove(&handle.id());
        }
        self.load_states.insert(handle.id(), state);
        self.changed.push(handle.id());
    }

    /// Drops the data and the state of an asset, and returns whether the store knew it.
    ///
    /// From then on the state of the asset is `NotLoaded`, as for an asset that the store
    /// never had. A thread that holds the data ([`Assets::share`]) keeps it.
    pub fn discard(&mut self, id: AssetId) -> bool {
        let had_data = self.assets.remove(&id).is_some();
        let had_state = self.load_states.remove(&id).is_some();
        if had_data || had_state {
            self.changed.push(id);
        }
        had_data || had_state
    }

    /// Whether a state changed since the last call of [`Assets::take_changes`].
    pub fn has_changes(&self) -> bool {
        !self.changed.is_empty()
    }

    /// The assets whose state changed since the last call, in the order of the changes.
    /// An asset that changed twice is there twice.
    pub fn take_changes(&mut self) -> Vec<AssetId> {
        std::mem::take(&mut self.changed)
    }

    /// Returns an iterator over all assets.
    pub fn iter(&self) -> impl Iterator<Item = (&AssetId, &T)> {
        self.assets.iter().map(|(id, asset)| (id, asset.as_ref()))
    }

    /// Returns the number of assets in storage.
    pub fn len(&self) -> usize {
        self.assets.len()
    }

    /// Returns true if there are no assets in storage.
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    /// Clears all assets and their load states from storage.
    pub fn clear(&mut self) {
        self.assets.clear();
        self.load_states.clear();
        self.changed.clear();
    }

    /// Returns true if the storage contains an asset with the given handle.
    pub fn contains(&self, handle: &Handle<T>) -> bool {
        self.assets.contains_key(&handle.id())
    }
}

impl<T: Clone> Assets<T> {
    /// Gets a mutable reference to an asset by its ID directly.
    ///
    /// If a thread holds the data ([`Assets::share`]), the store gets a copy of its own
    /// first, and the thread keeps what it has.
    pub fn get_mut_by_id(&mut self, id: AssetId) -> Option<&mut T> {
        self.assets.get_mut(&id).map(Arc::make_mut)
    }

    /// Gets a mutable reference to an asset by its handle. See [`Assets::get_mut_by_id`].
    pub fn get_mut(&mut self, handle: &Handle<T>) -> Option<&mut T> {
        self.get_mut_by_id(handle.id())
    }

    /// Removes an asset from storage and returns it.
    ///
    /// Also removes the associated load state. The data is copied if a thread still holds
    /// it.
    pub fn remove(&mut self, handle: &Handle<T>) -> Option<T> {
        self.load_states.remove(&handle.id());
        self.assets.remove(&handle.id()).map(Arc::unwrap_or_clone)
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
    fn a_discarded_asset_is_not_loaded_and_its_data_is_dropped() {
        let mut assets = Assets::new();
        let handle = assets.add(Arc::new(7));
        let data = Arc::clone(assets.get(&handle).expect("the data"));
        assets.take_changes();

        assert!(assets.discard(handle.id()));
        assert_eq!(assets.load_state(&handle), LoadState::NotLoaded);
        assert!(assets.is_empty());
        assert_eq!(Arc::strong_count(&data), 1, "the store dropped its data");
        assert_eq!(assets.take_changes(), vec![handle.id()]);

        assert!(!assets.discard(handle.id()));
        assert!(!assets.has_changes());

        // An asset that failed has a state and no data.
        assets.set_load_state(&handle, LoadState::Failed("no such file".to_string()));
        assert!(assets.discard(handle.id()));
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
        values.sort_unstable();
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

        assets.set_load_state(&handle2, LoadState::Loaded);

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

    #[test]
    fn assets_insert_with_id() {
        let mut assets = Assets::new();
        let id = AssetId::new(12345);
        let handle = assets.insert_with_id(id, "test".to_string());

        assert_eq!(handle.id(), id);
        assert_eq!(assets.get(&handle), Some(&"test".to_string()));
        assert_eq!(assets.load_state(&handle), LoadState::Loaded);
    }

    #[test]
    fn assets_get_by_id() {
        let mut assets = Assets::new();
        let id = AssetId::new(99999);
        assets.insert_with_id(id, 42);

        assert_eq!(assets.get_by_id(id), Some(&42));
        assert_eq!(assets.get_by_id(AssetId::new(1)), None);
    }

    #[test]
    fn assets_get_mut_by_id() {
        let mut assets = Assets::new();
        let id = AssetId::new(11111);
        assets.insert_with_id(id, 100);

        if let Some(value) = assets.get_mut_by_id(id) {
            *value = 200;
        }

        assert_eq!(assets.get_by_id(id), Some(&200));
    }

    #[test]
    fn assets_contains_id() {
        let mut assets = Assets::new();
        let id = AssetId::new(55555);
        assets.insert_with_id(id, "test".to_string());

        assert!(assets.contains_id(id));
        assert!(!assets.contains_id(AssetId::new(1)));
    }

    #[test]
    fn assets_insert_with_guid_derived_id() {
        use crate::guid::AssetGuid;

        let mut assets = Assets::new();
        let guid = AssetGuid::from_bytes([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
        let id = AssetId::from_guid(&guid);
        let handle = assets.insert_with_id(id, "asset from guid".to_string());

        // Can retrieve using the same GUID-derived ID
        let same_id = AssetId::from_guid(&guid);
        assert_eq!(
            assets.get_by_id(same_id),
            Some(&"asset from guid".to_string())
        );
        assert_eq!(assets.get(&handle), Some(&"asset from guid".to_string()));
    }

    // REQ-ASSET-005, criterion 4
    #[test]
    fn req_asset_005_an_asset_has_data_only_while_it_is_loaded() {
        let mut assets = Assets::new();
        let handle = assets.add("data".to_string());
        assert_eq!(assets.get(&handle), Some(&"data".to_string()));

        assets.set_load_state(&handle, LoadState::Failed("gone".to_string()));
        assert_eq!(assets.get(&handle), None);
        assert_eq!(assets.load_state(&handle).error(), Some("gone"));

        assets.insert_with_id(handle.id(), "again".to_string());
        assert!(assets.load_state(&handle).is_loaded());
        assert_eq!(assets.get(&handle), Some(&"again".to_string()));
    }

    // REQ-ASSET-006, criteria 3 and 5
    #[test]
    fn req_asset_006_each_change_of_state_is_remembered_once() {
        let mut assets = Assets::new();
        assert!(assets.take_changes().is_empty());

        let loaded = assets.add(1);
        let failed: Handle<i32> = Handle::new(AssetId::generate());
        assets.set_load_state(&failed, LoadState::Loading);
        assets.set_load_state(&failed, LoadState::Loading);
        assets.set_load_state(&failed, LoadState::Failed("no file".to_string()));

        let changes = assets.take_changes();
        assert_eq!(changes, vec![loaded.id(), failed.id(), failed.id()]);
        assert!(assets.take_changes().is_empty());
    }

    #[test]
    fn shared_data_is_not_copied_and_keeps_its_value() {
        let mut assets = Assets::new();
        let handle = assets.add("first".to_string());
        let shared = assets.share(handle.id()).expect("the data");
        assert!(std::ptr::eq(
            shared.as_ref(),
            assets.get(&handle).expect("the data")
        ));

        assets
            .get_mut(&handle)
            .expect("the data")
            .push_str(", changed");
        assert_eq!(*shared, "first");
        assert_eq!(
            assets.get(&handle).map(String::as_str),
            Some("first, changed")
        );
        assert!(assets.share(AssetId::generate()).is_none());
    }
}
