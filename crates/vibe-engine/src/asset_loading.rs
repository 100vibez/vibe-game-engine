//! Loading the assets that entities name, into the stores of the world (REQ-ASSET-005 to 008).
//!
//! A store, `Assets<T>`, holds the data and the state of every asset of one kind: models
//! (`GltfScene`), the pictures of materials (`EncodedImage`) and sky pictures (`HdrImage`).
//! The systems here run in the phase `Derive`, after the handle components were written. They
//! read the file of each asset that is new, put the result into its store and send an event
//! for each asset that became loaded or failed.
//!
//! The file is read when the system runs, so the frame waits for it. An asset that failed is
//! reported once and is not read again.

use std::collections::HashMap;
use std::path::Path;

use vibe_assets::{
    AssetId, AssetNames, AssetPath, AssetReader, AssetRoot, Assets, EncodedImage, GltfLoader,
    GltfScene, Handle, HandleUntyped, HdrImage, HdrLoader, LoadState,
};
use vibe_core::ecs::{
    Changed, Component, Entity, EventWriter, OptionalRes, Query, RemovedComponents, ResMut,
    Resource, World,
};

/// An asset that something names, with its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Named {
    /// A model.
    Model(AssetId),
    /// A picture of a material.
    Image(AssetId),
    /// A picture of the sky.
    Sky(AssetId),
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

/// For each model, the pictures that its file names as files of their own: one place for each
/// texture of the file, in its order.
#[derive(Default)]
pub(crate) struct ModelImages(HashMap<AssetId, Vec<Option<AssetId>>>);
vibe_core::resource!(ModelImages);

/// What the systems of a frame pass on to each other.
#[derive(Default)]
pub(crate) struct AssetWork {
    /// The assets that changed handle components name.
    pub wanted: Vec<Named>,
    /// The entities whose handle components were written or removed.
    pub entities: Vec<Entity>,
    /// Whether an asset changed its state in this frame.
    pub states_changed: bool,
}
vibe_core::resource!(AssetWork);

/// A handle component, for the systems that load and mark.
pub(crate) trait AssetHandles: Component {
    /// Calls `each` with every asset that the component names.
    fn named(&self, each: &mut dyn FnMut(Named));
}

/// Notes the assets and the entities of the handle components that changed.
pub(crate) fn note_changed<H: AssetHandles>(
    changed: Query<(Entity, &H), Changed<H>>,
    mut removed: RemovedComponents<H>,
    mut work: ResMut<AssetWork>,
) {
    let removed: Vec<Entity> = removed.read().collect();
    if removed.is_empty() && changed.is_empty() {
        return;
    }
    work.entities.extend(removed);
    for (entity, handles) in changed.iter() {
        work.entities.push(entity);
        handles.named(&mut |named| work.wanted.push(named));
    }
}

/// The stores and the pictures of the models, for the system that loads.
type StoresMut<'w> = (
    ResMut<'w, Assets<GltfScene>>,
    ResMut<'w, Assets<EncodedImage>>,
    ResMut<'w, Assets<HdrImage>>,
    ResMut<'w, ModelImages>,
);

/// Loads the assets that were noted, and sends an event for each change of state.
///
/// A resource is written only when there is something to load or to report, so a frame in
/// which nothing changed leaves all of them as they were.
pub(crate) fn load_assets(
    mut work: ResMut<AssetWork>,
    mut names: ResMut<AssetNames>,
    (mut models, mut images, mut skies, mut model_images): StoresMut<'_>,
    (reader, root): (OptionalRes<AssetReader>, OptionalRes<AssetRoot>),
    (mut loaded, mut failed): (EventWriter<AssetLoaded>, EventWriter<AssetFailed>),
) {
    if !work.wanted.is_empty() {
        let wanted = std::mem::take(&mut work.wanted);
        let stores = Stores {
            models: Some(&*models),
            images: Some(&*images),
            skies: Some(&*skies),
            model_images: None,
        };
        if wanted.iter().any(|named| stores.is_new(*named)) {
            let mut loader = Loader {
                reader: reader.get().cloned().unwrap_or_default(),
                root: root.get().cloned().unwrap_or_default(),
                names: &mut names,
                models: &mut models,
                images: &mut images,
                skies: &mut skies,
                model_images: &mut model_images,
            };
            for named in wanted {
                loader.load(named);
            }
        }
    }
    let mut send = |id: AssetId, state: LoadState| {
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
    };
    let mut changed = false;
    changed |= report(&mut models, &mut send);
    changed |= report(&mut images, &mut send);
    changed |= report(&mut skies, &mut send);
    if changed {
        work.states_changed = true;
    }
}

/// Calls `send` with each asset of a store that changed its state, and with its state now.
/// Returns whether there was a change.
fn report<T: Send + Sync + 'static>(
    store: &mut ResMut<Assets<T>>,
    send: &mut dyn FnMut(AssetId, LoadState),
) -> bool {
    if !store.has_changes() {
        return false;
    }
    let mut changed = store.take_changes();
    changed.sort_unstable_by_key(AssetId::id);
    changed.dedup();
    for id in changed {
        send(id, store.load_state(&Handle::new(id)));
    }
    true
}

/// Loads assets into the stores of a world that has no systems. A world without the stores
/// gets them.
///
/// An asset that is loading, loaded or failed is left as it is.
pub(crate) fn load(world: &mut World, wanted: &[Named]) {
    let stores = Stores::of(world);
    let is_new = |named: &&Named| stores.is_new(**named);
    let wanted: Vec<Named> = wanted.iter().filter(is_new).copied().collect();
    if wanted.is_empty() {
        return;
    }
    let reader = world.get_resource::<AssetReader>().cloned();
    let root = world.get_resource::<AssetRoot>().cloned();
    let mut names: AssetNames = take(world);
    let mut models: Assets<GltfScene> = take(world);
    let mut images: Assets<EncodedImage> = take(world);
    let mut skies: Assets<HdrImage> = take(world);
    let mut model_images: ModelImages = take(world);
    let mut loader = Loader {
        reader: reader.unwrap_or_default(),
        root: root.unwrap_or_default(),
        names: &mut names,
        models: &mut models,
        images: &mut images,
        skies: &mut skies,
        model_images: &mut model_images,
    };
    for named in wanted {
        loader.load(named);
    }
    // Nothing reads the changes of a world without systems.
    models.take_changes();
    images.take_changes();
    skies.take_changes();
    world.insert_resource(names);
    world.insert_resource(models);
    world.insert_resource(images);
    world.insert_resource(skies);
    world.insert_resource(model_images);
}

fn take<R: Resource + Default>(world: &mut World) -> R {
    world.remove_resource::<R>().unwrap_or_default()
}

/// What loading works with.
struct Loader<'a> {
    reader: AssetReader,
    root: AssetRoot,
    names: &'a mut AssetNames,
    models: &'a mut Assets<GltfScene>,
    images: &'a mut Assets<EncodedImage>,
    skies: &'a mut Assets<HdrImage>,
    model_images: &'a mut ModelImages,
}

impl Loader<'_> {
    fn load(&mut self, named: Named) {
        match named {
            Named::Model(id) => self.model(id),
            Named::Image(id) => {
                let (reader, file) = (&self.reader, self.file_of(id));
                load_into(self.images, id, "texture", file, |file| {
                    let bytes = reader.read(file).map_err(|err| err.to_string())?;
                    EncodedImage::new(bytes).map_err(|err| err.to_string())
                });
            }
            Named::Sky(id) => {
                let (reader, file) = (&self.reader, self.file_of(id));
                load_into(self.skies, id, "sky picture", file, |file| {
                    let bytes = reader.read(file).map_err(|err| err.to_string())?;
                    HdrLoader::load_from_bytes(&bytes).map_err(|err| err.to_string())
                });
            }
        }
    }

    /// The file of an asset, if the asset has a name.
    fn file_of(&self, id: AssetId) -> Option<String> {
        let name = self.names.name_of(id)?;
        Some(self.root.file_of(name.as_str()))
    }

    /// Loads a model, and the pictures that its materials name as files of their own.
    fn model(&mut self, id: AssetId) {
        let (reader, file) = (&self.reader, self.file_of(id));
        let read = |file: &str| GltfLoader::load_with(reader, file).map_err(|err| err.to_string());
        if !load_into(self.models, id, "model", file, read) {
            return;
        }
        let Some(scene) = self.models.get_by_id(id) else {
            return;
        };
        let used = used_textures(scene);
        let files = scene.textures.iter().enumerate().map(|(index, texture)| {
            let file = texture.path.as_deref().filter(|_| used.contains(&index))?;
            Some(name_under(&self.root, file))
        });
        let files: Vec<Option<String>> = files.collect();
        let mut images = Vec::with_capacity(files.len());
        for name in files {
            let image = name.map(|name| self.names.handle::<EncodedImage>(&name).id());
            if let Some(image) = image {
                self.load(Named::Image(image));
            }
            images.push(image);
        }
        self.model_images.0.insert(id, images);
    }
}

/// The textures of a file that one of its materials shows.
fn used_textures(scene: &GltfScene) -> Vec<usize> {
    let of_material = |material: &vibe_assets::GltfMaterial| {
        [
            material.base_color_texture_index,
            material.metallic_roughness_texture_index,
            material.normal_texture_index,
            material.emissive_texture_index,
            material.occlusion_texture_index,
        ]
    };
    let used = scene.materials.iter().flat_map(of_material);
    used.flatten().collect()
}

/// The name of a file: its path against the asset root. A file outside the root keeps its
/// path.
fn name_under(root: &AssetRoot, file: &Path) -> String {
    let name = file.strip_prefix(root.folder()).unwrap_or(file);
    name.to_string_lossy().into_owned()
}

/// Reads an asset that is new to its store, and sets its state. Returns whether the asset was
/// loaded by this call.
///
/// A failure is written to the log here, once: the state `Failed` keeps the asset from being
/// read again (REQ-ASSET-008).
fn load_into<T>(
    store: &mut Assets<T>,
    id: AssetId,
    kind: &str,
    file: Option<String>,
    read: impl FnOnce(&str) -> Result<T, String>,
) -> bool {
    let handle = Handle::new(id);
    if !store.load_state(&handle).is_not_loaded() {
        return false;
    }
    store.set_load_state(&handle, LoadState::Loading);
    let asset = match &file {
        Some(file) => read(file),
        None => Err("the asset has no name".to_string()),
    };
    match asset {
        Ok(asset) => {
            store.insert_with_id(id, asset);
            true
        }
        Err(reason) => {
            let file = file.as_deref().unwrap_or("without a name");
            log::error!("Failed to load the {kind} '{file}': {reason}");
            store.set_load_state(&handle, LoadState::Failed(reason));
            false
        }
    }
}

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
    model_images: Option<&'a ModelImages>,
}

impl<'a> Stores<'a> {
    /// The stores of a world. A world without them has no asset.
    pub fn of(world: &'a World) -> Self {
        Self {
            models: world.get_resource(),
            images: world.get_resource(),
            skies: world.get_resource(),
            model_images: world.get_resource(),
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

    /// Whether nothing has tried to load an asset yet.
    fn is_new(&self, named: Named) -> bool {
        fn is_new<T>(store: Option<&Assets<T>>, id: AssetId) -> bool {
            store.is_none_or(|store| store.load_state(&Handle::new(id)).is_not_loaded())
        }
        match named {
            Named::Model(id) => is_new(self.models, id),
            Named::Image(id) => is_new(self.images, id),
            Named::Sky(id) => is_new(self.skies, id),
        }
    }

    /// The picture file of a texture of a model, if the texture is a file of its own.
    pub fn image_of(&self, model: AssetId, texture: usize) -> Option<AssetId> {
        let images = self.model_images?.0.get(&model)?;
        images.get(texture).copied().flatten()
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
