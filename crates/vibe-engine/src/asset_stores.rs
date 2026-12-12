//! The stores of the assets, as the renderer and the loading code read them.

use std::sync::Arc;

use vibe_assets::{AssetId, Assets, EncodedImage, GltfScene, Handle, HdrImage, LoadState};
use vibe_core::ecs::World;
use vibe_text::FontFile;

use crate::asset_loading::{ModelImages, Named};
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
    model_images: Option<&'a ModelImages>,
    /// See [`AssetUses::removals`].
    removals: u64,
}

impl<'a> Stores<'a> {
    /// The stores that a system has in its hands.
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
            model_images: None,
            removals: 0,
        }
    }

    /// The stores of a world. A world without them has no asset.
    pub fn of(world: &'a World) -> Self {
        Self {
            models: world.get_resource(),
            images: world.get_resource(),
            skies: world.get_resource(),
            fonts: world.get_resource(),
            model_images: world.get_resource(),
            removals: world
                .get_resource::<AssetUses>()
                .map_or(0, AssetUses::removals),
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
        }
    }

    /// Whether an asset is loaded.
    pub fn is_loaded(&self, named: Named) -> bool {
        match named {
            Named::Model(id) => matches!(self.model(id), Found::Loaded(_)),
            Named::Image(id) => matches!(self.image(id), Found::Loaded(_)),
            Named::Sky(id) => matches!(self.sky(id), Found::Loaded(_)),
            Named::Font(id) => matches!(self.font(id), Found::Loaded(_)),
        }
    }

    /// Changes with every frame in which an asset was removed from its store.
    pub fn removals(&self) -> u64 {
        self.removals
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
