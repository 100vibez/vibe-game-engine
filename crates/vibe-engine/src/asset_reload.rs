//! An asset whose file changed is read again into the same handle (REQ-ASSET-029; step 5 of
//! ADR-0115, ADR-0120).
//!
//! The file is read and decoded on another thread ([`reread`]), as loading does; what was read
//! takes the place of the asset in its store ([`put_reread`]), and the renderer drops its
//! copies of the asset ([`AssetReloads`]). A file that cannot be read keeps the asset as it
//! was, with a warning. Models, pictures of materials and sprites, sky pictures and sounds
//! are read again; fonts, sheets, the tiles of tile maps and the sounds of surfaces are not.

use std::time::Duration;

use vibe_assets::{
    AssetId, AssetNames, AssetReader, AssetRoot, Assets, EncodedImage, GltfScene, Handle, HdrImage,
    Sheet, TileGrid,
};
use vibe_audio::{Sound, StreamedSound, SurfaceSounds};
use vibe_core::ecs::{Resource, World};
use vibe_core::Time;
use vibe_text::FontFile;

use crate::asset_loader::{read, Content, Loader};
use crate::asset_loading::{ModelImages, Named};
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
    let id = names.find::<()>(path)?.id();
    let name = names.name_of(id)?.as_str().to_owned();
    let kinds = [
        Named::Model(id),
        Named::Image(id),
        Named::Sky(id),
        Named::Sound(id),
        Named::Stream(id),
    ];
    let named: Vec<Named> = kinds.into_iter().filter(|n| is_done(world, *n)).collect();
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

/// Whether an asset is loaded or failed in its store.
fn is_done(world: &World, named: Named) -> bool {
    fn done<T: Send + Sync + 'static>(world: &World, id: AssetId) -> bool {
        let store = world.get_resource::<Assets<T>>();
        let state = store.map(|store| store.load_state(&Handle::new(id)));
        state.is_some_and(|state| state.is_loaded() || state.is_failed())
    }
    match named {
        Named::Model(id) => done::<GltfScene>(world, id),
        Named::Image(id) => done::<EncodedImage>(world, id),
        Named::Sky(id) => done::<HdrImage>(world, id),
        Named::Sound(id) => done::<Sound>(world, id),
        Named::Stream(id) => done::<StreamedSound>(world, id),
        Named::Font(_) | Named::Sheet(_) | Named::Tiles(_) | Named::Surface(_) => false,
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
        Named::Surface(_) => "sounds of a surface",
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
    let mut names: AssetNames = take(world);
    let mut models: Assets<GltfScene> = take(world);
    let mut images: Assets<EncodedImage> = take(world);
    let mut skies: Assets<HdrImage> = take(world);
    let mut fonts: Assets<FontFile> = take(world);
    let mut sounds: Assets<Sound> = take(world);
    let mut streams: Assets<StreamedSound> = take(world);
    let mut sheets: Assets<Sheet> = take(world);
    let mut tiles: Assets<TileGrid> = take(world);
    let mut surfaces: Assets<SurfaceSounds> = take(world);
    let mut model_images: ModelImages = take(world);
    let mut loader = Loader {
        reader: world
            .get_resource::<AssetReader>()
            .cloned()
            .unwrap_or_default(),
        root: world
            .get_resource::<AssetRoot>()
            .cloned()
            .unwrap_or_default(),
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
        model_images: &mut model_images,
    };
    work(&mut loader, &mut uses, now);
    world.insert_resource(uses);
    world.insert_resource(names);
    world.insert_resource(models);
    world.insert_resource(images);
    world.insert_resource(skies);
    world.insert_resource(fonts);
    world.insert_resource(sounds);
    world.insert_resource(streams);
    world.insert_resource(sheets);
    world.insert_resource(tiles);
    world.insert_resource(surfaces);
    world.insert_resource(model_images);
}

fn take<R: Resource + Default>(world: &mut World) -> R {
    world.remove_resource::<R>().unwrap_or_default()
}

#[cfg(test)]
mod tests;
