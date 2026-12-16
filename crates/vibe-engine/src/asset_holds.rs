//! A game keeps an asset loaded without an entity (REQ-ASSET-011).

use std::collections::HashMap;

use vibe_assets::{AssetNames, EncodedImage, GltfScene, Handle, HdrImage, Sheet, TileGrid};
use vibe_audio::{Sound, SoundDescription, StreamedSound, SurfaceSounds};
use vibe_core::ecs::{Res, ResMut};
use vibe_core::Time;
use vibe_text::FontFile;

use crate::asset_loading::{AssetWork, Named};
use crate::asset_uses::AssetUses;

mod kinds {
    /// The kinds of asset that the engine loads by name.
    #[derive(Clone, Copy)]
    pub enum Kind {
        Model,
        Image,
        Sky,
        Font,
        Sound,
        Stream,
        Sheet,
        Tiles,
        Surface,
        Computed,
    }

    /// A type of asset data, with its kind.
    pub trait OfKind {
        const KIND: Kind;
    }
}
use kinds::{Kind, OfKind};

/// A kind of asset that a game can hold: a model (`GltfScene`), a picture of a material
/// (`EncodedImage`), a sky picture (`HdrImage`), a font (`FontFile`), a sound, decoded
/// (`Sound`) or for streaming (`StreamedSound`), a sheet with its picture (`Sheet`), the
/// tiles of a layer of a tile map (`TileGrid`), the sounds of a surface (`SurfaceSounds`), or
/// the description of a computed sound (`SoundDescription`).
pub trait HeldAsset: OfKind {}

impl OfKind for GltfScene {
    const KIND: Kind = Kind::Model;
}
impl HeldAsset for GltfScene {}

impl OfKind for EncodedImage {
    const KIND: Kind = Kind::Image;
}
impl HeldAsset for EncodedImage {}

impl OfKind for HdrImage {
    const KIND: Kind = Kind::Sky;
}
impl HeldAsset for HdrImage {}

impl OfKind for FontFile {
    const KIND: Kind = Kind::Font;
}
impl HeldAsset for FontFile {}

impl OfKind for Sound {
    const KIND: Kind = Kind::Sound;
}
impl HeldAsset for Sound {}

impl OfKind for StreamedSound {
    const KIND: Kind = Kind::Stream;
}
impl HeldAsset for StreamedSound {}

impl OfKind for Sheet {
    const KIND: Kind = Kind::Sheet;
}
impl HeldAsset for Sheet {}

impl OfKind for TileGrid {
    const KIND: Kind = Kind::Tiles;
}
impl HeldAsset for TileGrid {}

impl OfKind for SurfaceSounds {
    const KIND: Kind = Kind::Surface;
}
impl HeldAsset for SurfaceSounds {}

impl OfKind for SoundDescription {
    const KIND: Kind = Kind::Computed;
}
impl HeldAsset for SoundDescription {}

fn named<T: HeldAsset>(handle: Handle<T>) -> Named {
    match T::KIND {
        Kind::Model => Named::Model(handle.id()),
        Kind::Image => Named::Image(handle.id()),
        Kind::Sky => Named::Sky(handle.id()),
        Kind::Font => Named::Font(handle.id()),
        Kind::Sound => Named::Sound(handle.id()),
        Kind::Stream => Named::Stream(handle.id()),
        Kind::Sheet => Named::Sheet(handle.id()),
        Kind::Tiles => Named::Tiles(handle.id()),
        Kind::Surface => Named::Surface(handle.id()),
        Kind::Computed => Named::Computed(handle.id()),
    }
}

/// The assets that a game holds, so that they are loaded and stay loaded while no entity
/// uses them.
///
/// A game that knows what it will need holds it: the models of the next level, or the
/// picture of an effect that is spawned often. The engine starts to load a held asset in the
/// phase `Derive` of the frame of the hold, and does not remove it
/// ([`AssetRemovalWait`](crate::prelude::AssetRemovalWait)) until the hold has ended. The
/// state of the asset is in its store, as for every asset. A name whose file is missing
/// gives a handle too, and the state of the asset becomes `Failed`.
///
/// Two holds of one asset need two ends.
///
/// ```
/// use vibe_engine::assets::GltfScene;
/// use vibe_engine::ecs::ResMut;
/// use vibe_engine::prelude::*;
///
/// fn hold_the_next_level(mut holds: ResMut<AssetHolds>, mut names: ResMut<AssetNames>) {
///     let tree: Handle<GltfScene> = holds.hold(&mut names, "models/tree.glb");
///     // Later, when the level is over:
///     holds.end(tree);
/// }
/// ```
#[derive(Default)]
pub struct AssetHolds {
    held: HashMap<Named, usize>,
    /// Holds that began since the engine last counted.
    begun: Vec<Named>,
    /// Holds that ended since the engine last counted.
    ended: Vec<Named>,
}
vibe_core::resource!(AssetHolds);

impl AssetHolds {
    /// Holds the asset of a name, and returns its handle. `names` is the table of names of
    /// the world.
    pub fn hold<T: HeldAsset>(&mut self, names: &mut AssetNames, name: &str) -> Handle<T> {
        let handle = names.handle::<T>(name);
        let named = named(handle);
        *self.held.entry(named).or_default() += 1;
        self.begun.push(named);
        handle
    }

    /// Ends one hold of an asset. From then on the asset is removed when nothing has used it
    /// for the wait. An asset that is not held is left as it is.
    pub fn end<T: HeldAsset>(&mut self, handle: Handle<T>) {
        let named = named(handle);
        let Some(count) = self.held.get_mut(&named) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            self.held.remove(&named);
        }
        self.ended.push(named);
    }

    /// The number of holds of an asset.
    #[must_use]
    pub fn count<T: HeldAsset>(&self, handle: Handle<T>) -> usize {
        let named = named(handle);
        self.held.get(&named).copied().unwrap_or(0)
    }
}

/// Counts the holds that began and ended as uses, and asks for the assets of new holds.
pub(crate) fn count_holds(
    mut holds: ResMut<AssetHolds>,
    mut uses: ResMut<AssetUses>,
    mut work: ResMut<AssetWork>,
    time: Res<Time>,
) {
    if holds.begun.is_empty() && holds.ended.is_empty() {
        return;
    }
    for named in std::mem::take(&mut holds.begun) {
        uses.begin(named);
        work.wanted.push(named);
    }
    for named in std::mem::take(&mut holds.ended) {
        uses.end(named, time.elapsed());
    }
}
