//! An asset whose file changed is read again into the same handle (REQ-ASSET-029; step 5 of
//! ADR-0115, ADR-0120).
//!
//! The file is read and decoded on another thread ([`reread`]), as loading does; what was read
//! takes the place of the asset in its store ([`put_reread`]), and the renderer drops its
//! copies of the asset ([`AssetReloads`]). A file that cannot be read keeps the asset as it
//! was, with a warning. Models, pictures of materials and sprites, sky pictures, sounds and
//! the descriptions of computed sounds (`.vsound`) are read again; fonts, sheets, the tiles
//! of tile maps and the sounds of surfaces are not.

use std::time::Duration;

use vibe_assets::{
    AssetId, AssetNames, AssetReader, AssetRoot, Assets, EncodedImage, Handle, HdrImage, LoadState,
    Model,
};
use vibe_audio::{Sound, SoundDescription, StreamedSound};
use vibe_core::ecs::{Resource, World};
use vibe_core::Time;

use crate::asset_loader::{read, Content, Loader, TakenStores};
use crate::asset_loading::Named;
use crate::asset_uses::AssetUses;

/// How many reloads the resource remembers for the renderer, which looks at every frame.
const REMEMBERED: usize = 256;

/// The assets that were read again, for the renderer: it drops its copies of each, once.
#[derive(Debug, Default)]
pub(crate) struct AssetReloads {
    /// Changes with each file that was read again.
    count: u64,
    /// The last assets read again, each with the count that it gave.
    recent: Vec<(u64, AssetId)>,
}
vibe_core::resource!(AssetReloads);

impl AssetReloads {
    /// Changes with each file that was read again.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The assets read again after the count `seen`.
    pub fn since(&self, seen: u64) -> Vec<AssetId> {
        let after = self.recent.iter().filter(|(count, _)| *count > seen);
        after.map(|(_, id)| *id).collect()
    }

    /// Notes that the assets `ids` were read again.
    fn note(&mut self, ids: &[AssetId]) {
        self.count += 1;
        self.recent.extend(ids.iter().map(|id| (self.count, *id)));
        let over = self.recent.len().saturating_sub(REMEMBERED);
        self.recent.drain(..over);
    }
}

/// What a file is read again for: its name, the file, and its assets.
#[derive(Debug, Clone)]
pub(crate) struct RereadWork {
    /// The name of the file, as the game names its assets.
    pub path: String,
    file: String,
    named: Vec<Named>,
    reader: AssetReader,
}

/// A file that was read again, with what each of its assets became.
pub(crate) struct Reread {
    path: String,
    file: String,
    read: Vec<(Named, Result<Content, String>)>,
}

/// The work of reading the file named `path` again: the assets of the stores that it is the
/// file of, loaded or failed. `None` when the game has no such asset, or only one that is
/// not read again.
pub(crate) fn rereading(world: &World, path: &str) -> Option<RereadWork> {
    let names = world.get_resource::<AssetNames>()?;
    let ids = names.all_of(path);
    let name = names.path_of(path).as_str().to_owned();
    let is_done = |named: &Named| {
        let state = state_of(world, *named);
        state.is_loaded() || state.is_failed()
    };
    let kinds = ids.into_iter().flat_map(kinds_read_again);
    let named: Vec<Named> = kinds.filter(is_done).collect();
    if named.is_empty() {
        return None;
    }
    let root = world
        .get_resource::<AssetRoot>()
        .cloned()
        .unwrap_or_default();
    let reader = world.get_resource::<AssetReader>().cloned();
    Some(RereadWork {
        path: name.clone(),
        file: root.file_of(&name),
        named,
        reader: reader.unwrap_or_default(),
    })
}

/// Whether an asset with the path `path` has failed, of a kind that is read again.
pub(crate) fn has_failed(world: &World, path: &str) -> bool {
    let names = world.get_resource::<AssetNames>();
    let ids = names.map(|names| names.all_of(path)).unwrap_or_default();
    let mut kinds = ids.into_iter().flat_map(kinds_read_again);
    kinds.any(|named| state_of(world, named).is_failed())
}

/// The kinds of asset that are read again, for one handle.
fn kinds_read_again(id: AssetId) -> [Named; 6] {
    [
        Named::Model(id),
        Named::Image(id),
        Named::Sky(id),
        Named::Sound(id),
        Named::Stream(id),
        Named::Computed(id),
    ]
}

/// The state of an asset in its store. One of a kind that is not read again is not loaded.
fn state_of(world: &World, named: Named) -> LoadState {
    fn of<T: Send + Sync + 'static>(world: &World, id: AssetId) -> LoadState {
        let store = world.get_resource::<Assets<T>>();
        store.map_or(LoadState::NotLoaded, |store| {
            store.load_state(&Handle::new(id))
        })
    }
    match named {
        Named::Model(id) => of::<Model>(world, id),
        Named::Image(id) => of::<EncodedImage>(world, id),
        Named::Sky(id) => of::<HdrImage>(world, id),
        Named::Sound(id) => of::<Sound>(world, id),
        Named::Stream(id) => of::<StreamedSound>(world, id),
        Named::Computed(id) => of::<SoundDescription>(world, id),
        Named::Font(_) | Named::Sheet(_) | Named::Tiles(_) | Named::Surface(_) => {
            LoadState::NotLoaded
        }
    }
}

/// Reads and decodes the file of `work` for each of its assets. Any thread can call it.
pub(crate) fn reread(work: RereadWork) -> Reread {
    let RereadWork {
        path,
        file,
        named,
        reader,
    } = work;
    let read = named
        .into_iter()
        .map(|named| (named, read(&reader, named, &file)))
        .collect();
    Reread { path, file, read }
}

/// Puts what was read again into the stores, in place of the assets of the same handles,
/// and notes them for the renderer. A file that could not be read keeps its assets as they
/// were. Gives the lines that it wrote to the log: one for each asset read again, and a
/// warning for each that was not.
pub(crate) fn put_reread(world: &mut World, reread: Reread) -> Vec<String> {
    let Reread { path, file, read } = reread;
    let mut lines = Vec::new();
    let mut ids = Vec::new();
    with_loader(world, |loader, uses, now| {
        for (named, content) in read {
            let kind = kind_of(named);
            match content {
                Ok(content) => {
                    put(loader, uses, now, (named, &file), content);
                    ids.push(named.id());
                    let line = format!("Read the {kind} '{path}' again: its file changed");
                    log::info!("{line}");
                    lines.push(line);
                }
                Err(reason) => {
                    let line = format!(
                        "The file of the {kind} '{path}' changed and cannot be read: {reason}. \
                         The game keeps the {kind} as it was"
                    );
                    log::warn!("{line}");
                    lines.push(line);
                }
            }
        }
    });
    if !ids.is_empty() {
        let mut reloads = world.remove_resource::<AssetReloads>().unwrap_or_default();
        reloads.note(&ids);
        world.insert_resource(reloads);
    }
    lines
}

/// Puts `content` into the store of `named`. A model takes its pictures again: those that
/// it names now and that are not loaded are loaded here, and it uses them in place of those
/// that it named before (REQ-ASSET-010).
fn put(
    loader: &mut Loader<'_>,
    uses: &mut AssetUses,
    now: Duration,
    (named, file): (Named, &str),
    content: Content,
) {
    let before = match named {
        Named::Model(id) => loader.model_images.remove(id),
        _ => Vec::new(),
    };
    let Some((asset, after)) = loader.finish(named, file, Ok(content)) else {
        return;
    };
    for image in &after {
        loader.load(Named::Image(*image));
        if !before.contains(image) {
            uses.begin(Named::Image(*image));
        }
    }
    for image in before.iter().filter(|image| !after.contains(image)) {
        uses.end(Named::Image(*image), now);
    }
    loader.insert_with_pictures(named.id(), asset);
}

/// The kind of an asset, for the log.
fn kind_of(named: Named) -> &'static str {
    match named {
        Named::Model(_) => "model",
        Named::Image(_) => "picture",
        Named::Sky(_) => "sky picture",
        Named::Sound(_) | Named::Stream(_) => "sound",
        Named::Font(_) => "font",
        Named::Sheet(_) => "sheet",
        Named::Tiles(_) => "tiles",
        Named::Surface(_) => "surface sounds",
        Named::Computed(_) => "sound description",
    }
}

/// Calls `work` with a loader over the stores of `world`, the uses of the assets and the
/// time of the game. The stores keep their changes, so that the systems of the next frame
/// send their events.
fn with_loader(world: &mut World, work: impl FnOnce(&mut Loader<'_>, &mut AssetUses, Duration)) {
    let now = world
        .get_resource::<Time>()
        .map_or(Duration::ZERO, Time::elapsed);
    let mut uses: AssetUses = take(world);
    let mut stores = TakenStores::take(world);
    work(&mut stores.loader(world), &mut uses, now);
    world.insert_resource(uses);
    stores.give_back(world, true);
}

fn take<R: Resource + Default>(world: &mut World) -> R {
    world.remove_resource::<R>().unwrap_or_default()
}

#[cfg(test)]
mod tests;
