//! The uses of each asset, and the removal of an asset that nothing uses (REQ-ASSET-010).
//!
//! A use is a handle component on an entity that exists, a hold of a game
//! ([`AssetHolds`](crate::asset_holds::AssetHolds)), or a model or a sheet whose file names a
//! picture.
//! The count follows the components as they come and go. A handle that a game keeps does not
//! count.

use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

use vibe_assets::{Assets, EncodedImage, GltfScene, Handle, HdrImage, LoadState, Sheet, TileGrid};
use vibe_audio::{Sound, SoundDescription, StreamedSound, SurfaceSounds};
use vibe_core::ecs::{Entity, OptionalRes, Res, ResMut};
use vibe_core::Time;
use vibe_text::FontFile;

use crate::asset_loading::{ModelImages, Named};

/// How long the engine keeps an asset that nothing uses.
///
/// A use of an asset is a component that names it, on an entity that exists, or a hold of
/// [`AssetHolds`](crate::prelude::AssetHolds). When an asset has had no use for this long,
/// the engine removes it: its data leaves the store, its state becomes `NotLoaded`, and the
/// renderer frees its copies. An asset that is used again before that is kept, and its file
/// is not read again. One that is used again later is read again. An asset that failed has
/// no data and keeps its state.
///
/// The time is that of `Time`. All removals of a frame happen at one point, in the phase
/// `Derive`. With a wait of zero, an asset is removed in the frame in which its last use
/// ended.
///
/// The default is 5 seconds. A game that changes scenes sets a wait that is longer than the
/// time between the removal of one scene and the entities of the next:
///
/// ```
/// use std::time::Duration;
/// use vibe_engine::prelude::*;
///
/// let game = Game::new().resource(AssetRemovalWait(Duration::from_secs(30)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetRemovalWait(pub Duration);
vibe_core::resource!(AssetRemovalWait);

impl Default for AssetRemovalWait {
    fn default() -> Self {
        Self(Duration::from_secs(5))
    }
}

/// The uses of one asset.
#[derive(Clone, Copy, Default)]
struct Uses {
    count: usize,
    /// When the last use that ended did so, by `Time::elapsed`.
    last_end: Duration,
}

/// The stores, as the removal writes them.
pub(crate) struct StoresMut<'a> {
    pub models: &'a mut Assets<GltfScene>,
    pub images: &'a mut Assets<EncodedImage>,
    pub skies: &'a mut Assets<HdrImage>,
    pub fonts: &'a mut Assets<FontFile>,
    pub sounds: &'a mut Assets<Sound>,
    pub streams: &'a mut Assets<StreamedSound>,
    pub sheets: &'a mut Assets<Sheet>,
    pub tiles: &'a mut Assets<TileGrid>,
    pub surfaces: &'a mut Assets<SurfaceSounds>,
    pub descriptions: &'a mut Assets<SoundDescription>,
    pub model_images: &'a mut ModelImages,
}

impl StoresMut<'_> {
    fn state(&self, named: Named) -> LoadState {
        match named {
            Named::Model(id) => self.models.load_state(&Handle::new(id)),
            Named::Image(id) => self.images.load_state(&Handle::new(id)),
            Named::Sky(id) => self.skies.load_state(&Handle::new(id)),
            Named::Font(id) => self.fonts.load_state(&Handle::new(id)),
            Named::Sound(id) => self.sounds.load_state(&Handle::new(id)),
            Named::Stream(id) => self.streams.load_state(&Handle::new(id)),
            Named::Sheet(id) => self.sheets.load_state(&Handle::new(id)),
            Named::Tiles(id) => self.tiles.load_state(&Handle::new(id)),
            Named::Surface(id) => self.surfaces.load_state(&Handle::new(id)),
            Named::Computed(id) => self.descriptions.load_state(&Handle::new(id)),
        }
    }

    fn discard(&mut self, named: Named) {
        match named {
            Named::Model(id) => self.models.discard(id),
            Named::Image(id) => self.images.discard(id),
            Named::Sky(id) => self.skies.discard(id),
            Named::Font(id) => self.fonts.discard(id),
            Named::Sound(id) => self.sounds.discard(id),
            Named::Stream(id) => self.streams.discard(id),
            Named::Sheet(id) => self.sheets.discard(id),
            Named::Tiles(id) => self.tiles.discard(id),
            Named::Surface(id) => self.surfaces.discard(id),
            Named::Computed(id) => self.descriptions.discard(id),
        };
    }
}

/// How often each asset is used, and since when an asset has no use.
#[derive(Default)]
pub(crate) struct AssetUses {
    uses: HashMap<Named, Uses>,
    /// What each handle component of each entity names.
    named: HashMap<(Entity, TypeId), Vec<Named>>,
    /// The assets without a use.
    unused: HashSet<Named>,
    /// The number of frames in which an asset was removed.
    removals: u64,
}
vibe_core::resource!(AssetUses);

impl AssetUses {
    /// Changes with every frame in which an asset was removed. The renderer frees its
    /// copies when it sees another value.
    pub fn removals(&self) -> u64 {
        self.removals
    }

    /// Whether an asset has no use, and can be removed when its wait is over.
    pub fn has_unused(&self) -> bool {
        !self.unused.is_empty()
    }

    /// A handle component of an entity names these assets now.
    pub fn set(&mut self, entity: Entity, component: TypeId, named: Vec<Named>, now: Duration) {
        for named in &named {
            self.begin(*named);
        }
        let before = self.named.insert((entity, component), named);
        for named in before.unwrap_or_default() {
            self.end(named, now);
        }
    }

    /// An entity has lost a handle component.
    pub fn clear(&mut self, entity: Entity, component: TypeId, now: Duration) {
        for named in self.named.remove(&(entity, component)).unwrap_or_default() {
            self.end(named, now);
        }
    }

    /// A use of an asset begins.
    pub fn begin(&mut self, named: Named) {
        self.uses.entry(named).or_default().count += 1;
        self.unused.remove(&named);
    }

    /// A use of an asset ends at the time `now`.
    pub fn end(&mut self, named: Named, now: Duration) {
        let Some(uses) = self.uses.get_mut(&named) else {
            return;
        };
        uses.count = uses.count.saturating_sub(1);
        uses.last_end = uses.last_end.max(now);
        if uses.count == 0 {
            self.unused.insert(named);
        }
    }

    /// Whether the wait of an asset without a use is over. `state` answers with the state
    /// of an asset in its store.
    pub fn has_due(
        &self,
        now: Duration,
        wait: Duration,
        state: impl Fn(Named) -> LoadState,
    ) -> bool {
        !self.due(now, wait, &state).is_empty()
    }

    /// Removes every asset that has had no use for `wait`, and returns how many.
    ///
    /// An asset that is still loading stays until it is loaded or failed, and one that
    /// failed keeps its state. A model or a sheet that is removed ends its uses of the pictures
    /// of its file, as of the time at which its own last use ended. So a picture that only the
    /// model used goes in the same frame.
    pub fn remove_unused(
        &mut self,
        now: Duration,
        wait: Duration,
        stores: &mut StoresMut<'_>,
    ) -> usize {
        let mut removed = 0;
        loop {
            let due = self.due(now, wait, &|named| stores.state(named));
            if due.is_empty() {
                break;
            }
            for (named, last_end) in due {
                removed += usize::from(self.remove(named, last_end, stores));
            }
        }
        if removed > 0 {
            self.removals += 1;
        }
        removed
    }

    /// Forgets the uses of an asset, and removes it from its store if it is loaded. Returns
    /// whether it was. `last_end` is when its last use ended.
    fn remove(&mut self, named: Named, last_end: Duration, stores: &mut StoresMut<'_>) -> bool {
        self.unused.remove(&named);
        self.uses.remove(&named);
        // An asset that failed has no data, and keeps its state: it is not read again
        // (REQ-ASSET-008).
        if !stores.state(named).is_loaded() {
            return false;
        }
        stores.discard(named);
        if let Named::Model(file) | Named::Sheet(file) = named {
            for image in stores.model_images.remove(file) {
                self.end(Named::Image(image), last_end);
            }
        }
        true
    }

    /// The assets whose wait is over, each with the time at which its last use ended.
    fn due(
        &self,
        now: Duration,
        wait: Duration,
        state: &dyn Fn(Named) -> LoadState,
    ) -> Vec<(Named, Duration)> {
        let last_end = |named: &Named| self.uses.get(named).map_or(now, |uses| uses.last_end);
        let is_due = |named: &&Named| {
            now.saturating_sub(last_end(named)) >= wait && !state(**named).is_loading()
        };
        let due = self.unused.iter().filter(is_due);
        due.map(|named| (*named, last_end(named))).collect()
    }
}

/// The stores and the pictures of the models, for the system that removes.
type Stores<'w> = (
    ResMut<'w, Assets<GltfScene>>,
    ResMut<'w, Assets<EncodedImage>>,
    ResMut<'w, Assets<HdrImage>>,
    ResMut<'w, Assets<FontFile>>,
    ResMut<'w, ModelImages>,
    (ResMut<'w, Assets<Sound>>, ResMut<'w, Assets<StreamedSound>>),
    (
        ResMut<'w, Assets<Sheet>>,
        ResMut<'w, Assets<TileGrid>>,
        ResMut<'w, Assets<SurfaceSounds>>,
        ResMut<'w, Assets<SoundDescription>>,
    ),
);

/// Removes the assets that nothing has used for the wait of [`AssetRemovalWait`].
///
/// This is the one point of a frame at which an asset is removed. A resource is written
/// only in a frame in which the wait of an asset is over.
pub(crate) fn remove_unused(
    mut uses: ResMut<AssetUses>,
    time: Res<Time>,
    wait: OptionalRes<AssetRemovalWait>,
    stores: Stores<'_>,
) {
    if !uses.has_unused() {
        return;
    }
    let (mut models, mut images, mut skies, mut fonts, mut model_images, sounds, flat) = stores;
    let ((mut sounds, mut streams), (mut sheets, mut tiles, mut surfaces, mut descriptions)) =
        (sounds, flat);
    let wait = wait.get().copied().unwrap_or_default().0;
    let now = time.elapsed();
    let state = |named| match named {
        Named::Model(id) => models.load_state(&Handle::new(id)),
        Named::Image(id) => images.load_state(&Handle::new(id)),
        Named::Sky(id) => skies.load_state(&Handle::new(id)),
        Named::Font(id) => fonts.load_state(&Handle::new(id)),
        Named::Sound(id) => sounds.load_state(&Handle::new(id)),
        Named::Stream(id) => streams.load_state(&Handle::new(id)),
        Named::Sheet(id) => sheets.load_state(&Handle::new(id)),
        Named::Tiles(id) => tiles.load_state(&Handle::new(id)),
        Named::Surface(id) => surfaces.load_state(&Handle::new(id)),
        Named::Computed(id) => descriptions.load_state(&Handle::new(id)),
    };
    if !uses.has_due(now, wait, state) {
        return;
    }
    let mut stores = StoresMut {
        models: &mut models,
        images: &mut images,
        skies: &mut skies,
        fonts: &mut fonts,
        sounds: &mut sounds,
        streams: &mut streams,
        sheets: &mut sheets,
        tiles: &mut tiles,
        surfaces: &mut surfaces,
        descriptions: &mut descriptions,
        model_images: &mut model_images,
    };
    uses.remove_unused(now, wait, &mut stores);
}
