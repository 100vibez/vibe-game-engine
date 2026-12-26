//! Asset storage for managing loaded assets.

use crate::handle::{AssetId, Handle};
use crate::load_state::LoadState;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// The last number that a store of this process gave to a change, or that a store was made
/// with. Every store counts on from it, so no two stores have a number in common
/// (REQ-ASSET-030).
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// The next number for a change in a store.
fn next_change() -> u64 {
    CHANGES.fetch_add(1, Ordering::Relaxed) + 1
}

/// A store of assets as a reader saw it, from [`Assets::outdated`]: which store it was, and
/// its last change. While a store gives an equal answer, what was made from its data is up
/// to date.
///
/// The default is that of no store, which no store ever gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StoreVersion {
    /// The number that the store was made with. It stays with the store when a game moves
    /// it, for example into the place of another.
    store: u64,
    /// The number of the last change that made something out of date.
    change: u64,
}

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
///
/// Whoever keeps something made from the data of an asset, as the renderer keeps textures
/// and meshes, learns from [`Assets::outdated`] and [`Assets::is_outdated`] when the data
/// has left the store or is no longer what it was (REQ-ASSET-030).
pub struct Assets<T> {
    assets: HashMap<AssetId, Kept<T>>,
    load_states: HashMap<AssetId, LoadState>,
    /// The assets whose state changed since the last call of `take_changes`.
    changed: Vec<AssetId>,
    /// Its change is the last time that the data of an asset left the store, other data
    /// took its place, or a caller got the data to change it; before the first, the number
    /// that the store was made with.
    version: StoreVersion,
}

/// The data of an asset, and the last change of the store when the data was put in or last
/// given out to be changed.
struct Kept<T> {
    data: Arc<T>,
    since: u64,
}
vibe_core::resource!(<T> Assets<T>);

impl<T> Assets<T> {
    /// Creates a new empty asset storage.
    pub fn new() -> Self {
        let store = next_change();
        Self {
            assets: HashMap::new(),
            load_states: HashMap::new(),
            changed: Vec::new(),
            version: StoreVersion {
                store,
                change: store,
            },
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
    /// The asset's load state is automatically set to `Loaded`. Data that the asset had
    /// before is replaced, and a copy made from it is out of date ([`Assets::is_outdated`]).
    pub fn insert_with_id(&mut self, id: AssetId, asset: T) -> Handle<T> {
        // Data under a handle that has none makes no copy out of date: if the handle had
        // data before, that was noted when it left.
        if self.assets.contains_key(&id) {
            self.version.change = next_change();
        }
        let kept = Kept {
            data: Arc::new(asset),
            since: self.version.change,
        };
        self.assets.insert(id, kept);
        self.load_states.insert(id, LoadState::Loaded);
        self.changed.push(id);
        Handle::new(id)
    }

    /// Gets an asset by its ID directly (without a handle).
    pub fn get_by_id(&self, id: AssetId) -> Option<&T> {
        self.assets.get(&id).map(|kept| kept.data.as_ref())
    }

    /// The data of an asset, to keep or to give to a thread. Nothing is copied.
    pub fn share(&self, id: AssetId) -> Option<Arc<T>> {
        self.assets.get(&id).map(|kept| Arc::clone(&kept.data))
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
            self.take_data(handle.id());
        }
        self.load_states.insert(handle.id(), state);
        self.changed.push(handle.id());
    }

    /// Drops the data and the state of an asset, and returns whether the store knew it.
    ///
    /// From then on the state of the asset is `NotLoaded`, as for an asset that the store
    /// never had. A thread that holds the data ([`Assets::share`]) keeps it.
    pub fn discard(&mut self, id: AssetId) -> bool {
        let had_data = self.take_data(id).is_some();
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
        self.assets
            .iter()
            .map(|(id, kept)| (id, kept.data.as_ref()))
    }

    /// Returns the number of assets in storage.
    pub fn len(&self) -> usize {
        self.assets.len()
    }

    /// Returns true if there are no assets in storage.
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    /// Clears all assets and their load states from storage. Each asset that the store
    /// knew has changed its state by this.
    pub fn clear(&mut self) {
        if !self.assets.is_empty() {
            self.version.change = next_change();
        }
        let mut known: Vec<AssetId> = self.load_states.keys().copied().collect();
        known.sort_unstable_by_key(AssetId::id);
        self.changed.extend(known);
        self.assets.clear();
        self.load_states.clear();
    }

    /// Changes whenever something that was made from the data of an asset of this store
    /// can be out of date: the data left the store ([`Assets::remove`], [`Assets::discard`],
    /// [`Assets::clear`], a state other than `Loaded`), other data was put under a handle
    /// ([`Assets::insert_with_id`]), or a caller got the data to change it
    /// ([`Assets::get_mut`]). While the answer is the same, every such copy is up to date.
    ///
    /// The answer names the store too. So it also changes when another store value takes
    /// the place of this one, and every copy made from this store is out of date there,
    /// whenever the other store was filled. A reader needs to do nothing for that.
    pub fn outdated(&self) -> StoreVersion {
        self.version
    }

    /// Whether a copy of the data of an asset is out of date, when the copy was made while
    /// [`Assets::outdated`] answered `seen`: the asset has no data now, or its data was put
    /// in, or given out to be changed, after that, or `seen` is the answer of another store.
    pub fn is_outdated(&self, id: AssetId, seen: StoreVersion) -> bool {
        let is_newer = |kept: &Kept<T>| kept.since > seen.change;
        seen.store != self.version.store || self.assets.get(&id).is_none_or(is_newer)
    }

    /// Takes the data of an asset out of the store, and notes that it left.
    fn take_data(&mut self, id: AssetId) -> Option<Arc<T>> {
        let kept = self.assets.remove(&id)?;
        self.version.change = next_change();
        Some(kept.data)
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
    ///
    /// The caller may change the data, so a copy made from it before is out of date from
    /// now on ([`Assets::is_outdated`]): the renderer makes its copy of the asset again.
    pub fn get_mut_by_id(&mut self, id: AssetId) -> Option<&mut T> {
        let kept = self.assets.get_mut(&id)?;
        self.version.change = next_change();
        kept.since = self.version.change;
        Some(Arc::make_mut(&mut kept.data))
    }

    /// Gets a mutable reference to an asset by its handle. See [`Assets::get_mut_by_id`].
    pub fn get_mut(&mut self, handle: &Handle<T>) -> Option<&mut T> {
        self.get_mut_by_id(handle.id())
    }

    /// Removes an asset from storage and returns it.
    ///
    /// Also removes the associated load state: the asset is `NotLoaded` from then on, which
    /// is a change of its state ([`Assets::take_changes`]). The data is copied if a thread
    /// still holds it.
    pub fn remove(&mut self, handle: &Handle<T>) -> Option<T> {
        let had_state = self.load_states.remove(&handle.id()).is_some();
        let data = self.take_data(handle.id());
        if had_state || data.is_some() {
            self.changed.push(handle.id());
        }
        data.map(Arc::unwrap_or_clone)
    }
}

impl<T> Default for Assets<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
