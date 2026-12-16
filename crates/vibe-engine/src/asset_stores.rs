//! The stores of the assets, as the renderer and the loading code read them.

use std::sync::Arc;

use vibe_assets::{
    AssetId, Assets, EncodedImage, GltfScene, Handle, HdrImage, LoadState, Sheet, TileGrid,
};
use vibe_audio::{Sound, SoundDescription, StreamedSound, SurfaceSounds};
use vibe_core::ecs::World;
use vibe_text::FontFile;

use crate::asset_loading::{ModelImages, Named};
use crate::asset_reload::AssetReloads;
use crate::asset_uses::AssetUses;

/// What the renderer finds for an asset in the stores.
pub(crate) enum Found<T> {
    /// The data of an asset that is loaded.
    Loaded(T),
    /// The asset is not loaded yet, and can still become loaded.
    Waiting,
    /// The asset failed.
    Failed,
}

/// The stores of a world, as the renderer reads them.
#[derive(Clone, Copy)]
pub(crate) struct Stores<'a> {
    models: Option<&'a Assets<GltfScene>>,
    images: Option<&'a Assets<EncodedImage>>,
    skies: Option<&'a Assets<HdrImage>>,
    fonts: Option<&'a Assets<FontFile>>,
    sounds: Option<&'a Assets<Sound>>,
    streams: Option<&'a Assets<StreamedSound>>,
    sheets: Option<&'a Assets<Sheet>>,
    tiles: Option<&'a Assets<TileGrid>>,
    surfaces: Option<&'a Assets<SurfaceSounds>>,
    descriptions: Option<&'a Assets<SoundDescription>>,
    model_images: Option<&'a ModelImages>,
    /// See [`AssetUses::removals`].
    removals: u64,
    /// The assets read again because their files changed (REQ-ASSET-029).
    reloads: Option<&'a AssetReloads>,
}

impl<'a> Stores<'a> {
    /// The stores that a system has in its hands. Those of the sounds, the sheets, the tiles,
    /// the surfaces and the descriptions are not among them: see [`Self::with_sounds`],
    /// [`Self::with_sheets`], [`Self::with_tiles`], [`Self::with_surfaces`] and
    /// [`Self::with_descriptions`].
    pub fn new(
        models: &'a Assets<GltfScene>,
        images: &'a Assets<EncodedImage>,
        skies: &'a Assets<HdrImage>,
        fonts: &'a Assets<FontFile>,
    ) -> Self {
        Self {
            models: Some(models),
            images: Some(images),
            skies: Some(skies),
            fonts: Some(fonts),
            sounds: None,
            streams: None,
            sheets: None,
            tiles: None,
            surfaces: None,
            descriptions: None,
            model_images: None,
            removals: 0,
            reloads: None,
        }
    }

    /// The same stores, with those of the sounds.
    pub fn with_sounds(
        mut self,
        sounds: &'a Assets<Sound>,
        streams: &'a Assets<StreamedSound>,
    ) -> Self {
        self.sounds = Some(sounds);
        self.streams = Some(streams);
        self
    }

    /// The same stores, with that of the sheets.
    pub fn with_sheets(mut self, sheets: &'a Assets<Sheet>) -> Self {
        self.sheets = Some(sheets);
        self
    }

    /// The same stores, with that of the tiles of tile maps.
    pub fn with_tiles(mut self, tiles: &'a Assets<TileGrid>) -> Self {
        self.tiles = Some(tiles);
        self
    }

    /// The same stores, with that of the sounds of surfaces.
    pub fn with_surfaces(mut self, surfaces: &'a Assets<SurfaceSounds>) -> Self {
        self.surfaces = Some(surfaces);
        self
    }

    /// The same stores, with that of the descriptions of computed sounds.
    pub fn with_descriptions(mut self, descriptions: &'a Assets<SoundDescription>) -> Self {
        self.descriptions = Some(descriptions);
        self
    }

    /// The stores of a world. A world without them has no asset.
    pub fn of(world: &'a World) -> Self {
        Self {
            models: world.get_resource(),
            images: world.get_resource(),
            skies: world.get_resource(),
            fonts: world.get_resource(),
            sounds: world.get_resource(),
            streams: world.get_resource(),
            sheets: world.get_resource(),
            tiles: world.get_resource(),
            surfaces: world.get_resource(),
            descriptions: world.get_resource(),
            model_images: world.get_resource(),
            removals: world
                .get_resource::<AssetUses>()
                .map_or(0, AssetUses::removals),
            reloads: world.get_resource(),
        }
    }

    /// A model.
    pub fn model(&self, id: AssetId) -> Found<&'a GltfScene> {
        find(self.models, id)
    }

    /// A picture of a material.
    pub fn image(&self, id: AssetId) -> Found<&'a EncodedImage> {
        find(self.images, id)
    }

    /// A picture of the sky.
    pub fn sky(&self, id: AssetId) -> Found<&'a HdrImage> {
        find(self.skies, id)
    }

    /// A font.
    pub fn font(&self, id: AssetId) -> Found<&'a FontFile> {
        find(self.fonts, id)
    }

    /// A sound.
    pub fn sound(&self, id: AssetId) -> Found<&'a Sound> {
        find(self.sounds, id)
    }

    /// The file of a sound that is streamed.
    pub fn stream(&self, id: AssetId) -> Found<&'a StreamedSound> {
        find(self.streams, id)
    }

    /// A sheet.
    pub fn sheet(&self, id: AssetId) -> Found<&'a Sheet> {
        find(self.sheets, id)
    }

    /// The tiles of a layer of a tile map.
    pub fn tiles(&self, id: AssetId) -> Found<&'a TileGrid> {
        find(self.tiles, id)
    }

    /// What a surface sounds like.
    pub fn surface(&self, id: AssetId) -> Found<&'a SurfaceSounds> {
        find(self.surfaces, id)
    }

    /// The description of a computed sound.
    pub fn description(&self, id: AssetId) -> Found<&'a SoundDescription> {
        find(self.descriptions, id)
    }

    /// A loaded model, to give to a thread. Nothing is copied.
    pub fn shared_model(&self, id: AssetId) -> Option<Arc<GltfScene>> {
        self.models?.share(id)
    }

    /// Whether an asset is not loaded yet, and can still become loaded.
    pub fn is_waiting(&self, named: Named) -> bool {
        match named {
            Named::Model(id) => matches!(self.model(id), Found::Waiting),
            Named::Image(id) => matches!(self.image(id), Found::Waiting),
            Named::Sky(id) => matches!(self.sky(id), Found::Waiting),
            Named::Font(id) => matches!(self.font(id), Found::Waiting),
            Named::Sound(id) => matches!(self.sound(id), Found::Waiting),
            Named::Stream(id) => matches!(self.stream(id), Found::Waiting),
            Named::Sheet(id) => matches!(self.sheet(id), Found::Waiting),
            Named::Tiles(id) => matches!(self.tiles(id), Found::Waiting),
            Named::Surface(id) => matches!(self.surface(id), Found::Waiting),
            Named::Computed(id) => matches!(self.description(id), Found::Waiting),
        }
    }

    /// Whether an asset is loaded.
    pub fn is_loaded(&self, named: Named) -> bool {
        match named {
            Named::Model(id) => matches!(self.model(id), Found::Loaded(_)),
            Named::Image(id) => matches!(self.image(id), Found::Loaded(_)),
            Named::Sky(id) => matches!(self.sky(id), Found::Loaded(_)),
            Named::Font(id) => matches!(self.font(id), Found::Loaded(_)),
            Named::Sound(id) => matches!(self.sound(id), Found::Loaded(_)),
            Named::Stream(id) => matches!(self.stream(id), Found::Loaded(_)),
            Named::Sheet(id) => matches!(self.sheet(id), Found::Loaded(_)),
            Named::Tiles(id) => matches!(self.tiles(id), Found::Loaded(_)),
            Named::Surface(id) => matches!(self.surface(id), Found::Loaded(_)),
            Named::Computed(id) => matches!(self.description(id), Found::Loaded(_)),
        }
    }

    /// Changes with every frame in which an asset was removed from its store.
    pub fn removals(&self) -> u64 {
        self.removals
    }

    /// Changes with each file whose assets were read again (REQ-ASSET-029).
    pub fn reloads(&self) -> u64 {
        self.reloads.map_or(0, AssetReloads::count)
    }

    /// The assets read again after the count `seen` of [`Self::reloads`].
    pub fn reloaded_since(&self, seen: u64) -> Vec<AssetId> {
        self.reloads
            .map_or_else(Vec::new, |reloads| reloads.since(seen))
    }

    /// Whether nothing has tried to load an asset yet.
    pub fn is_new(&self, named: Named) -> bool {
        fn is_new<T>(store: Option<&Assets<T>>, id: AssetId) -> bool {
            store.is_none_or(|store| store.load_state(&Handle::new(id)).is_not_loaded())
        }
        match named {
            Named::Model(id) => is_new(self.models, id),
            Named::Image(id) => is_new(self.images, id),
            Named::Sky(id) => is_new(self.skies, id),
            Named::Font(id) => is_new(self.fonts, id),
            Named::Sound(id) => is_new(self.sounds, id),
            Named::Stream(id) => is_new(self.streams, id),
            Named::Sheet(id) => is_new(self.sheets, id),
            Named::Tiles(id) => is_new(self.tiles, id),
            Named::Surface(id) => is_new(self.surfaces, id),
            Named::Computed(id) => is_new(self.descriptions, id),
        }
    }

    /// Why an asset failed, if it did.
    pub fn failure(&self, named: Named) -> Option<String> {
        fn reason<T>(store: Option<&Assets<T>>, id: AssetId) -> Option<String> {
            match store?.load_state(&Handle::new(id)) {
                LoadState::Failed(reason) => Some(reason),
                _ => None,
            }
        }
        match named {
            Named::Model(id) => reason(self.models, id),
            Named::Image(id) => reason(self.images, id),
            Named::Sky(id) => reason(self.skies, id),
            Named::Font(id) => reason(self.fonts, id),
            Named::Sound(id) => reason(self.sounds, id),
            Named::Stream(id) => reason(self.streams, id),
            Named::Sheet(id) => reason(self.sheets, id),
            Named::Tiles(id) => reason(self.tiles, id),
            Named::Surface(id) => reason(self.surfaces, id),
            Named::Computed(id) => reason(self.descriptions, id),
        }
    }

    /// The picture file of a texture of a model, if the texture is a file of its own.
    pub fn image_of(&self, model: AssetId, texture: usize) -> Option<AssetId> {
        self.model_images?.get(model, texture)
    }
}

fn find<T>(store: Option<&Assets<T>>, id: AssetId) -> Found<&T> {
    let Some(store) = store else {
        return Found::Waiting;
    };
    match store.get_by_id(id) {
        Some(asset) => Found::Loaded(asset),
        None if store.load_state(&Handle::new(id)).is_failed() => Found::Failed,
        None => Found::Waiting,
    }
}
