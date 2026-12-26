//! Loading the assets that entities name, into the stores of the world (REQ-ASSET-005 to 008).
//!
//! A store, `Assets<T>`, holds the data and the state of every asset of one kind: models
//! (`Model`), the pictures of materials (`EncodedImage`), sky pictures (`HdrImage`), fonts
//! (`FontFile`), sounds, decoded (`Sound`) or for streaming (`StreamedSound`), sheets
//! (`Sheet`), the tiles of layers of tile maps (`TileGrid`), the sounds of surfaces
//! (`SurfaceSounds`), and the descriptions of computed sounds (`SoundDescription`).
//! The systems here run in the phase `Derive`, after the handle components were written. They
//! give the file of each asset that is new to threads that read and decode it
//! (REQ-ASSET-009), take what the threads have finished into the stores, and send an event
//! for each asset that became loaded or failed.
//!
//! Frames go on while a file is read. An asset that failed is reported once and is not read
//! again.

use std::any::TypeId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use vibe_assets::{
    AssetId, AssetNames, AssetPath, AssetReader, AssetRoot, Assets, EncodedImage, Handle,
    HandleUntyped, HdrImage, LoadState, Model, Sheet, TileGrid,
};
use vibe_audio::{Sound, SoundDescription, StreamedSound, SurfaceSounds};
use vibe_core::ecs::{
    Changed, Component, Entity, EventWriter, OptionalRes, Query, RemovedComponents, Res, ResMut,
};
use vibe_core::Time;
use vibe_text::FontFile;

use crate::asset_holds::{named, HeldAsset};
use crate::asset_loader::Loader;
pub(crate) use crate::asset_loader::{fail_pictures, load};
use crate::asset_queue::{AssetBudget, AssetQueue, Done};
pub(crate) use crate::asset_stores::{Found, Outdated, Stores};
use crate::asset_uses::AssetUses;

/// An asset that something names, with its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Named {
    /// A model.
    Model(AssetId),
    /// A picture of a material.
    Image(AssetId),
    /// A picture of the sky.
    Sky(AssetId),
    /// The file of a font.
    Font(AssetId),
    /// A sound that is decoded whole before it plays.
    Sound(AssetId),
    /// The file of a sound that is decoded while it plays.
    Stream(AssetId),
    /// A sheet of sprites, with its picture.
    Sheet(AssetId),
    /// The tiles of a layer of a tile map.
    Tiles(AssetId),
    /// What a surface of the world sounds like.
    Surface(AssetId),
    /// The description of a sound that the engine computes: a `.vsound` file.
    Computed(AssetId),
}

impl Named {
    /// The handle of the asset.
    pub fn id(self) -> AssetId {
        match self {
            Self::Model(id)
            | Self::Image(id)
            | Self::Sky(id)
            | Self::Font(id)
            | Self::Sound(id)
            | Self::Stream(id)
            | Self::Sheet(id)
            | Self::Tiles(id)
            | Self::Surface(id)
            | Self::Computed(id) => id,
        }
    }
}

/// Sent when an asset becomes loaded (REQ-ASSET-006).
///
/// The state in the store is already `Loaded` when a system reads the event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetLoaded {
    /// The handle of the asset.
    pub asset: HandleUntyped,
    /// The name of the asset. `None` for an asset that was put into a store without a name.
    pub name: Option<AssetPath>,
}
vibe_core::event!(AssetLoaded);

/// Sent when an asset fails (REQ-ASSET-006).
///
/// The state in the store is already `Failed` when a system reads the event.
///
/// A picture of a material can fail after it was loaded: the renderer decodes its pixels
/// when it makes the texture, and a file that is damaged further in fails then
/// (REQ-ASSET-008).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetFailed {
    /// The handle of the asset.
    pub asset: HandleUntyped,
    /// The name of the asset. `None` for an asset that has no name.
    pub name: Option<AssetPath>,
    /// Why the asset is not loaded.
    pub reason: String,
}
vibe_core::event!(AssetFailed);

/// A picture that a model or a sheet names as a file of its own: the path as the model or
/// the sheet names it, and the handle of that file.
pub(crate) type FilePicture = (PathBuf, AssetId);

/// For each model, the pictures that its file names as files of their own: one place for each
/// texture of the file, in its order. For each sheet, its one picture.
#[derive(Default)]
pub(crate) struct ModelImages(HashMap<AssetId, Vec<Option<FilePicture>>>);
vibe_core::resource!(ModelImages);

impl ModelImages {
    /// Notes the pictures of a model or a sheet.
    pub fn insert(&mut self, model: AssetId, images: Vec<Option<FilePicture>>) {
        self.0.insert(model, images);
    }

    /// Forgets a model or a sheet, and returns the pictures that its file names as files of their own.
    pub fn remove(&mut self, model: AssetId) -> Vec<AssetId> {
        let images = self.0.remove(&model).unwrap_or_default();
        images
            .into_iter()
            .flatten()
            .map(|(_, image)| image)
            .collect()
    }

    /// The picture file of a texture of a model, if the texture is a file of its own.
    /// `named` is the path that the model in its store has for the texture now: a game may
    /// have put another model under the handle, and that one does not show the picture files
    /// of the model before (REQ-ASSET-030).
    pub fn get(&self, model: AssetId, texture: usize, named: Option<&Path>) -> Option<AssetId> {
        let (path, image) = self.0.get(&model)?.get(texture)?.as_ref()?;
        (named == Some(path.as_path())).then_some(*image)
    }
}

/// What the systems of a frame pass on to each other.
#[derive(Default)]
pub(crate) struct AssetWork {
    /// The assets that changed handle components name.
    pub wanted: Vec<Named>,
    /// The entities whose handle components were written or removed.
    pub entities: Vec<Entity>,
    /// Whether an asset changed its state in this frame.
    pub states_changed: bool,
    /// Whether an asset that was loaded failed in this frame, so that entities that did
    /// not wait have to be looked at too.
    pub loaded_failed: bool,
}
vibe_core::resource!(AssetWork);

/// A handle component, for the systems that load and mark.
pub(crate) trait AssetHandles: Component {
    /// Calls `each` with every asset that the component names.
    fn named(&self, each: &mut dyn FnMut(Named));
}

/// Notes the assets and the entities of the handle components that changed, and counts the
/// uses that began and ended with them (REQ-ASSET-010).
pub(crate) fn note_changed<H: AssetHandles>(
    changed: Query<(Entity, &H), Changed<H>>,
    mut removed: RemovedComponents<H>,
    mut work: ResMut<AssetWork>,
    mut uses: ResMut<AssetUses>,
    time: Res<Time>,
) {
    let removed: Vec<Entity> = removed.read().collect();
    if removed.is_empty() && changed.is_empty() {
        return;
    }
    let (component, now) = (TypeId::of::<H>(), time.elapsed());
    for entity in &removed {
        uses.clear(*entity, component, now);
    }
    work.entities.extend(removed);
    for (entity, handles) in changed.iter() {
        work.entities.push(entity);
        let mut named = Vec::new();
        handles.named(&mut |asset| named.push(asset));
        work.wanted.extend(&named);
        uses.set(entity, component, named, now);
    }
}

/// The stores and the pictures of the models, for the system that loads.
type StoresMut<'w> = (
    ResMut<'w, Assets<Model>>,
    ResMut<'w, Assets<EncodedImage>>,
    ResMut<'w, Assets<HdrImage>>,
    ResMut<'w, Assets<FontFile>>,
    ResMut<'w, ModelImages>,
    ResMut<'w, AssetUses>,
    (
        ResMut<'w, Assets<Sheet>>,
        ResMut<'w, Assets<TileGrid>>,
        ResMut<'w, Assets<SurfaceSounds>>,
        ResMut<'w, Assets<SoundDescription>>,
    ),
);

/// The stores of the sounds.
type SoundsMut<'w> = (ResMut<'w, Assets<Sound>>, ResMut<'w, Assets<StreamedSound>>);

/// Where the files are read, how much time taking them may use in a frame, and the time.
type Reading<'w> = (
    ResMut<'w, AssetQueue>,
    OptionalRes<'w, AssetBudget>,
    OptionalRes<'w, AssetReader>,
    OptionalRes<'w, AssetRoot>,
    Res<'w, Time>,
);

/// Gives the files of the assets that were noted to the threads, takes the assets that the
/// threads have finished into the stores, and sends an event for each change of state.
///
/// This is the one point of a frame at which an asset becomes loaded or failed. A resource
/// is written only when there is something to do, so a frame in which nothing changed leaves
/// all of them as they were.
pub(crate) fn load_assets(
    mut work: ResMut<AssetWork>,
    mut names: ResMut<AssetNames>,
    stores: StoresMut<'_>,
    (mut sounds, mut streams): SoundsMut<'_>,
    (mut queue, budget, reader, root, time): Reading<'_>,
    (mut loaded, mut failed): (EventWriter<AssetLoaded>, EventWriter<AssetFailed>),
) {
    let (mut models, mut images, mut skies, mut fonts, mut model_images, mut uses, flat) = stores;
    let (mut sheets, mut tiles, mut surfaces, mut descriptions) = flat;
    let wanted = take_wanted(&mut work);
    let known = Stores::new(&models, &images, &skies, &fonts).with_sounds(&sounds, &streams);
    let known = known
        .with_sheets(&sheets)
        .with_tiles(&tiles)
        .with_surfaces(&surfaces)
        .with_descriptions(&descriptions);
    let has_new = wanted.iter().any(|named| known.is_new(*named));
    let mut spent = Duration::ZERO;
    if has_new || queue.is_loading() {
        let mut loader = Loader {
            reader: reader.get().cloned().unwrap_or_default(),
            root: root.get().cloned().unwrap_or_default(),
            names: &mut names,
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
        let (budget, now) = (budget.get().copied().unwrap_or_default().0, time.elapsed());
        for named in wanted {
            begin(&mut loader, &mut queue, named);
        }
        let loaded_failed;
        (spent, loaded_failed) = take_finished(&mut loader, &mut queue, &mut uses, budget, now);
        if loaded_failed {
            work.loaded_failed = true;
        }
    }
    if queue.spent() != spent {
        queue.set_spent(spent);
    }
    let mut send = |id, state| send_event(&names, (&mut loaded, &mut failed), id, state);
    let mut reports = Reports::new(&mut send);
    reports.of(&mut models).of(&mut images).of(&mut skies);
    reports.of(&mut fonts).of(&mut sounds).of(&mut streams);
    reports.of(&mut sheets).of(&mut tiles).of(&mut surfaces);
    reports.of(&mut descriptions);
    reports.end(&mut work, &uses);
}

/// Sends the event of an asset that became loaded or failed.
fn send_event(
    names: &AssetNames,
    (loaded, failed): (&mut EventWriter<AssetLoaded>, &mut EventWriter<AssetFailed>),
    id: AssetId,
    state: LoadState,
) {
    let (asset, name) = (HandleUntyped::new(id), names.name_of(id).cloned());
    match state {
        LoadState::Loaded => loaded.send(AssetLoaded { asset, name }),
        LoadState::Failed(reason) => failed.send(AssetFailed {
            asset,
            name,
            reason,
        }),
        LoadState::NotLoaded | LoadState::Loading => {}
    }
}

/// The assets that were noted. The resource is written only when there are any.
fn take_wanted(work: &mut ResMut<AssetWork>) -> Vec<Named> {
    if work.wanted.is_empty() {
        return Vec::new();
    }
    std::mem::take(&mut work.wanted)
}

/// Sets a new asset to loading, and gives its file to the threads.
fn begin(loader: &mut Loader<'_>, queue: &mut AssetQueue, named: Named) {
    if let Some(file) = loader.begin(named) {
        queue.send(named, file, loader.reader.clone());
    }
}

/// Takes finished assets into the stores until the budget is used, and at least one.
///
/// A model that is read asks for the pictures that its file names, and becomes loaded when
/// they are loaded or failed. It counts as a use of each of them (REQ-ASSET-010). So an entity
/// never shows a model without its pictures. It is the same with a sheet and its picture.
///
/// Returns the time that it used, and whether an asset that was loaded failed: a picture
/// that the renderer could not decode (REQ-ASSET-008).
fn take_finished(
    loader: &mut Loader<'_>,
    queue: &mut AssetQueue,
    uses: &mut ResMut<AssetUses>,
    budget: Duration,
    now: Duration,
) -> (Duration, bool) {
    let start = Instant::now();
    let mut taken = 0;
    let mut loaded_failed = false;
    while taken == 0 || start.elapsed() < budget {
        let Some(done) = queue.next() else {
            break;
        };
        taken += 1;
        if is_overtaken(loader, &done) {
            continue;
        }
        loaded_failed |= done.content.is_err() && loader.images.contains_id(done.named.id());
        // A model that a game took out of its store and that is read again still has the
        // note of its pictures (REQ-ASSET-030). Their uses end when those of the file that
        // was read have begun, so a picture that both name stays.
        let before = match done.named {
            Named::Model(id) | Named::Sheet(id) => loader.model_images.remove(id),
            _ => Vec::new(),
        };
        let with_pictures = loader.finish(done.named, &done.file, done.content);
        if let Some((asset, images)) = with_pictures {
            for image in &images {
                // The model uses the picture until the model is removed.
                uses.begin(Named::Image(*image));
                begin(loader, queue, Named::Image(*image));
            }
            queue.keep(done.named.id(), asset, images);
        }
        for image in before {
            uses.end(Named::Image(image), now);
        }
    }
    for (id, asset) in queue.take_ready(|image| loader.is_done(image)) {
        // Data that a game put there while the pictures were read stays, as when the game
        // had put it over what was read.
        if loader.has_data(asset.named(id)) || loader.insert_with_pictures(id, asset) {
            continue;
        }
        // It failed, so it does not use its picture any more.
        for image in loader.model_images.remove(id) {
            uses.end(Named::Image(image), Duration::ZERO);
        }
    }
    (start.elapsed(), loaded_failed)
}

/// Whether what arrived says nothing about the asset any more (REQ-ASSET-030, criterion 8).
/// A file was read, and a game put data of its own under the handle meanwhile: the data
/// stays, whether the file could be read or not. Or the renderer could not decode a
/// picture, and the picture has other data by now.
fn is_overtaken(loader: &Loader<'_>, done: &Done) -> bool {
    match done.seen {
        Some(seen) => loader.images.is_outdated(done.named.id(), seen),
        None => loader.has_data(done.named),
    }
}

/// What the stores report in a frame: an event for each asset that changed its state, and
/// the assets that left their store.
struct Reports<'a> {
    send: &'a mut dyn FnMut(AssetId, LoadState),
    gone: Vec<Named>,
    changed: bool,
}

impl<'a> Reports<'a> {
    fn new(send: &'a mut dyn FnMut(AssetId, LoadState)) -> Self {
        let (gone, changed) = (Vec::new(), false);
        Self {
            send,
            gone,
            changed,
        }
    }

    /// Sends the state of each asset of a store that changed its state. Every store is
    /// asked, in the order of the calls.
    fn of<T: HeldAsset + Send + Sync + 'static>(
        &mut self,
        store: &mut ResMut<Assets<T>>,
    ) -> &mut Self {
        if !store.has_changes() {
            return self;
        }
        let mut changed = store.take_changes();
        changed.sort_unstable_by_key(AssetId::id);
        changed.dedup();
        for id in changed {
            let state = store.load_state(&Handle::new(id));
            if state.is_not_loaded() {
                self.gone.push(named(Handle::<T>::new(id)));
            }
            (self.send)(id, state);
        }
        self.changed = true;
        self
    }

    /// Notes that states changed, and notes the assets that left their store and are still
    /// used like assets that a component names anew: a game took them out of the store
    /// itself, and their files are read again in the next frame (REQ-ASSET-030). An asset
    /// that was removed after its wait has no use.
    fn end(self, work: &mut ResMut<AssetWork>, uses: &AssetUses) {
        if self.changed {
            work.states_changed = true;
        }
        let used = self.gone.into_iter().filter(|named| uses.is_used(*named));
        let used: Vec<Named> = used.collect();
        if !used.is_empty() {
            work.wanted.extend(used);
        }
    }
}

#[cfg(test)]
mod tests;
