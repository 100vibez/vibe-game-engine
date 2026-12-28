//! Reading the file of an asset, and putting what was read into its store.
//!
//! Reading and decoding need no part of the world, so any thread can do them ([`read`]).
//! Everything else happens where the stores are ([`Loader`]).

use std::path::{Path, PathBuf};

use vibe_assets::{
    read_model, AssetId, AssetNames, AssetReader, AssetRoot, Assets, EncodedImage, Handle,
    HdrImage, HdrLoader, ImportSettings, LoadState, Model, Sheet, TileGrid,
};
use vibe_audio::{Sound, SoundDescription, StreamedSound, SurfaceSounds};
use vibe_core::ecs::{Resource, World};
use vibe_text::FontFile;

use crate::asset_loading::{ModelImages, Named};
use crate::asset_stores::Stores;

/// What the file of an asset holds, read and decoded.
pub(crate) enum Content {
    Model(Model),
    Image(EncodedImage),
    Sky(HdrImage),
    Font(FontFile),
    Sound(Sound),
    Stream(StreamedSound),
    Sheet(Sheet),
    Tiles(TileGrid),
    Surface(SurfaceSounds),
    Computed(SoundDescription),
}

/// An asset whose file names pictures. It becomes loaded after them.
pub(crate) enum WithPictures {
    Model(Model),
    Sheet(Sheet),
}

impl WithPictures {
    /// The asset that it is the data of.
    pub fn named(&self, id: AssetId) -> Named {
        match self {
            Self::Model(_) => Named::Model(id),
            Self::Sheet(_) => Named::Sheet(id),
        }
    }
}

/// Reads and decodes the file of an asset. Any thread can call it.
pub(crate) fn read(reader: &AssetReader, named: Named, file: &str) -> Result<Content, String> {
    let bytes = || reader.read(file).map_err(|err| err.to_string());
    match named {
        Named::Model(_) => {
            let mut scene = read_model(reader, file).map_err(|err| err.to_string())?;
            let settings = import_settings(reader, file);
            scene.picture_settings = settings.picture();
            if let Some(luminance) = emissive_luminance(&settings, file) {
                scene.emissive_luminance = luminance;
            }
            scene.level_sizes = level_sizes(settings, file);
            Ok(Content::Model(scene))
        }
        Named::Image(_) => {
            let image = EncodedImage::new(bytes()?);
            let image = image.map_err(|err| err.to_string())?;
            let settings = import_settings(reader, file).picture();
            Ok(Content::Image(image.with_settings(settings)))
        }
        Named::Sky(_) => {
            let picture = HdrLoader::load_from_bytes(&bytes()?);
            picture.map(Content::Sky).map_err(|err| err.to_string())
        }
        Named::Font(_) => {
            let font = FontFile::new(bytes()?).map(Content::Font);
            font.ok_or_else(|| "the file is not a font that can be read".to_string())
        }
        Named::Sound(_) => {
            let sound = Sound::decode(bytes()?).map(Content::Sound);
            sound.map_err(|err| err.to_string())
        }
        Named::Stream(_) => {
            let sound = StreamedSound::new(bytes()?).map(Content::Stream);
            sound.map_err(|err| err.to_string())
        }
        Named::Sheet(_) => read_sheet(&bytes()?).map(Content::Sheet),
        Named::Tiles(_) => parse_text(&bytes()?, TileGrid::parse).map(Content::Tiles),
        Named::Surface(_) => parse_text(&bytes()?, SurfaceSounds::parse).map(Content::Surface),
        Named::Computed(_) => parse_text(&bytes()?, SoundDescription::parse).map(Content::Computed),
    }
}

/// Reads a file of the engine that a person writes as text, with `parse`.
fn parse_text<T, E: ToString>(
    bytes: &[u8],
    parse: impl FnOnce(&str) -> Result<T, E>,
) -> Result<T, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "the file is not text in UTF-8")?;
    parse(text).map_err(|err| err.to_string())
}

/// Reads the content of a sheet file.
pub(crate) fn read_sheet(bytes: &[u8]) -> Result<Sheet, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "the file is not text in UTF-8")?;
    Sheet::parse(text).map_err(|err| err.to_string())
}

/// The import settings beside a file, such as how textures are made from its pictures
/// (REQ-RND-038, REQ-RND-041). Settings that cannot be read do not keep the asset from being
/// loaded.
fn import_settings(reader: &AssetReader, file: &str) -> ImportSettings {
    let settings = ImportSettings::beside(reader, file).unwrap_or_else(|err| {
        log::error!("The import settings of '{file}' are not used: {err}");
        None
    });
    settings.unwrap_or_default()
}

/// The sizes at which the levels of detail of a model change, from its import settings. Sizes
/// that cannot be used are reported and left out (REQ-RND-155, criterion 2).
fn level_sizes(settings: ImportSettings, file: &str) -> Vec<f32> {
    let sizes = settings.lod_sizes.unwrap_or_default();
    if vibe_assets::are_level_sizes(&sizes) {
        return sizes;
    }
    log::warn!(
        "The import settings of '{file}' ask for the level sizes {sizes:?}. They must be above 0 \
         and get smaller, so the sizes of the engine are used."
    );
    Vec::new()
}

/// The luminance of an emissive value of 1 in a model, if its settings give one that can be
/// used (REQ-RND-059).
fn emissive_luminance(settings: &ImportSettings, file: &str) -> Option<f32> {
    let luminance = settings.emissive_luminance?;
    if luminance.is_finite() && luminance >= 0.0 {
        return Some(luminance);
    }
    log::error!(
        "The emissive luminance {luminance} of '{file}' is not used: it is not a luminance"
    );
    None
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
    let mut stores = TakenStores::take(world);
    let mut loader = stores.loader(world);
    for named in wanted {
        loader.load(named);
    }
    stores.give_back(world, false);
}

/// The table of names and the stores of a world, taken out of it while a [`Loader`] works on
/// them, and put back after.
pub(crate) struct TakenStores {
    names: AssetNames,
    models: Assets<Model>,
    images: Assets<EncodedImage>,
    skies: Assets<HdrImage>,
    fonts: Assets<FontFile>,
    sounds: Assets<Sound>,
    streams: Assets<StreamedSound>,
    sheets: Assets<Sheet>,
    tiles: Assets<TileGrid>,
    surfaces: Assets<SurfaceSounds>,
    descriptions: Assets<SoundDescription>,
    model_images: ModelImages,
}

impl TakenStores {
    /// Takes the table and the stores out of `world`; those that it does not have are new.
    pub fn take(world: &mut World) -> Self {
        Self {
            names: take(world),
            models: take(world),
            images: take(world),
            skies: take(world),
            fonts: take(world),
            sounds: take(world),
            streams: take(world),
            sheets: take(world),
            tiles: take(world),
            surfaces: take(world),
            descriptions: take(world),
            model_images: take(world),
        }
    }

    /// A loader over the stores, which reads the files of `world`.
    pub fn loader(&mut self, world: &World) -> Loader<'_> {
        Loader {
            reader: world.get_resource().cloned().unwrap_or_default(),
            root: world.get_resource().cloned().unwrap_or_default(),
            names: &mut self.names,
            models: &mut self.models,
            images: &mut self.images,
            skies: &mut self.skies,
            fonts: &mut self.fonts,
            sounds: &mut self.sounds,
            streams: &mut self.streams,
            sheets: &mut self.sheets,
            tiles: &mut self.tiles,
            surfaces: &mut self.surfaces,
            descriptions: &mut self.descriptions,
            model_images: &mut self.model_images,
        }
    }

    /// Puts the table and the stores back into `world`. The stores keep their changes for
    /// the systems of the next frame when `keep_changes` is on; a world without systems,
    /// where nothing reads them, does not keep them.
    pub fn give_back(self, world: &mut World, keep_changes: bool) {
        world.insert_resource(self.names);
        give_back(world, self.models, keep_changes);
        give_back(world, self.images, keep_changes);
        give_back(world, self.skies, keep_changes);
        give_back(world, self.fonts, keep_changes);
        give_back(world, self.sounds, keep_changes);
        give_back(world, self.streams, keep_changes);
        give_back(world, self.sheets, keep_changes);
        give_back(world, self.tiles, keep_changes);
        give_back(world, self.surfaces, keep_changes);
        give_back(world, self.descriptions, keep_changes);
        world.insert_resource(self.model_images);
    }
}

/// Puts a store back into a world, without its changes unless `keep_changes` is on.
fn give_back<T: Send + Sync + 'static>(
    world: &mut World,
    mut store: Assets<T>,
    keep_changes: bool,
) {
    if !keep_changes {
        store.take_changes();
    }
    world.insert_resource(store);
}

/// Sets pictures that the renderer could not decode to failed, in a world that has no
/// systems, and writes the line to the log for each.
pub(crate) fn fail_pictures(world: &mut World, pictures: Vec<(AssetId, String, String)>) {
    let Some(mut images) = world.get_resource_mut::<Assets<EncodedImage>>() else {
        return;
    };
    for (id, file, reason) in pictures {
        log::error!("Failed to load the texture '{file}': {reason}");
        images.set_load_state(&Handle::new(id), LoadState::Failed(reason));
    }
    // Nothing reads the changes of a world without systems.
    images.take_changes();
}

fn take<R: Resource + Default>(world: &mut World) -> R {
    world.remove_resource::<R>().unwrap_or_default()
}

/// What loading works with: the files, the table of names and the stores.
pub(crate) struct Loader<'a> {
    pub reader: AssetReader,
    pub root: AssetRoot,
    pub names: &'a mut AssetNames,
    pub models: &'a mut Assets<Model>,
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

impl Loader<'_> {
    /// Loads an asset now: the caller waits for its file. An asset that is loading, loaded
    /// or failed is left as it is.
    pub fn load(&mut self, named: Named) {
        let Some(file) = self.begin(named) else {
            return;
        };
        let content = read(&self.reader, named, &file);
        if let Some((asset, images)) = self.finish(named, &file, content) {
            for image in images {
                self.load(Named::Image(image));
            }
            self.insert_with_pictures(named.id(), asset);
        }
    }

    /// Sets an asset that is new to its store to the state loading, and returns its file.
    /// `None` for an asset that is not new, and for one without a name, which fails here.
    pub fn begin(&mut self, named: Named) -> Option<String> {
        if !self.stores().is_new(named) {
            return None;
        }
        self.set_state(named, LoadState::Loading);
        let file = self.names.file_of(named.id(), &self.root);
        file.map_err(|none| self.fail(named, &none.name, none.reason))
            .ok()
    }

    /// The stores, to ask about an asset of any kind.
    fn stores(&self) -> Stores<'_> {
        let stores = Stores::new(self.models, self.images, self.skies, self.fonts);
        let stores = stores.with_sounds(self.sounds, self.streams);
        let stores = stores.with_sheets(self.sheets).with_tiles(self.tiles);
        stores
            .with_surfaces(self.surfaces)
            .with_descriptions(self.descriptions)
    }

    /// Whether an asset has data in its store.
    pub fn has_data(&self, named: Named) -> bool {
        self.stores().is_loaded(named)
    }

    /// Takes what was read from the file of an asset: the asset becomes loaded or failed.
    ///
    /// A model is not loaded yet. It is given back with the pictures that its materials name
    /// as files of their own, and a sheet with its picture: the caller loads them, and then
    /// gives the model or the sheet to [`Self::insert_with_pictures`].
    pub fn finish(
        &mut self,
        named: Named,
        file: &str,
        content: Result<Content, String>,
    ) -> Option<(WithPictures, Vec<AssetId>)> {
        match content {
            Err(reason) => self.fail(named, file, reason),
            Ok(Content::Image(image)) => {
                self.images.insert_with_id(named.id(), image);
            }
            Ok(Content::Sky(picture)) => {
                self.skies.insert_with_id(named.id(), picture);
            }
            Ok(Content::Font(font)) => {
                self.fonts.insert_with_id(named.id(), font);
            }
            Ok(Content::Sound(sound)) => {
                self.sounds.insert_with_id(named.id(), sound);
            }
            Ok(Content::Stream(sound)) => {
                self.streams.insert_with_id(named.id(), sound);
            }
            Ok(Content::Tiles(grid)) => {
                self.tiles.insert_with_id(named.id(), grid);
            }
            Ok(Content::Surface(surface)) => {
                self.surfaces.insert_with_id(named.id(), surface);
            }
            Ok(Content::Computed(description)) => {
                self.descriptions.insert_with_id(named.id(), description);
            }
            Ok(Content::Model(scene)) => {
                let images = self.images_of(named.id(), &scene);
                return Some((WithPictures::Model(scene), images));
            }
            Ok(Content::Sheet(sheet)) => {
                let picture = self.names.handle::<EncodedImage>(sheet.picture()).id();
                let noted = (PathBuf::from(sheet.picture()), picture);
                self.model_images.insert(named.id(), vec![Some(noted)]);
                return Some((WithPictures::Sheet(sheet), vec![picture]));
            }
        }
        None
    }

    /// Puts a model or a sheet into its store, after its pictures are loaded or failed.
    /// Returns whether it is loaded: a sheet with a rectangle that is not in its picture
    /// fails here, where the size of the picture is known.
    pub fn insert_with_pictures(&mut self, id: AssetId, asset: WithPictures) -> bool {
        let sheet = match asset {
            WithPictures::Model(scene) => {
                self.models.insert_with_id(id, scene);
                return true;
            }
            WithPictures::Sheet(sheet) => sheet,
        };
        let picture = self.names.handle::<EncodedImage>(sheet.picture());
        let picture = self.images.get(&picture);
        let checked = picture.map(|picture| sheet.check_picture(picture.width(), picture.height()));
        if let Some(Err(error)) = checked {
            let name = self.names.name_of(id);
            let file = name.map(|name| self.root.file_of(name.as_str()));
            self.fail(
                Named::Sheet(id),
                &file.unwrap_or_default(),
                error.to_string(),
            );
            return false;
        }
        self.sheets.insert_with_id(id, sheet);
        true
    }

    /// Whether a picture is loaded or failed.
    pub fn is_done(&self, image: AssetId) -> bool {
        let state = self.images.load_state(&Handle::new(image));
        state.is_loaded() || state.is_failed()
    }

    /// Notes the pictures that the materials of a model name as files of their own, each
    /// with the handle of its name, and returns them.
    fn images_of(&mut self, model: AssetId, scene: &Model) -> Vec<AssetId> {
        let used = used_textures(scene);
        let mut images = Vec::with_capacity(scene.textures.len());
        for (index, texture) in scene.textures.iter().enumerate() {
            let file = texture.path.as_deref().filter(|_| used.contains(&index));
            let name = file.map(|file| name_under(&self.root, file));
            let image = name.map(|name| self.names.handle::<EncodedImage>(&name).id());
            images.push(
                file.zip(image)
                    .map(|(file, image)| (file.to_path_buf(), image)),
            );
        }
        let files = images.iter().flatten().map(|(_, image)| *image).collect();
        self.model_images.insert(model, images);
        files
    }

    fn set_state(&mut self, named: Named, state: LoadState) {
        match named {
            Named::Model(id) => self.models.set_load_state(&Handle::new(id), state),
            Named::Image(id) => self.images.set_load_state(&Handle::new(id), state),
            Named::Sky(id) => self.skies.set_load_state(&Handle::new(id), state),
            Named::Font(id) => self.fonts.set_load_state(&Handle::new(id), state),
            Named::Sound(id) => self.sounds.set_load_state(&Handle::new(id), state),
            Named::Stream(id) => self.streams.set_load_state(&Handle::new(id), state),
            Named::Sheet(id) => self.sheets.set_load_state(&Handle::new(id), state),
            Named::Tiles(id) => self.tiles.set_load_state(&Handle::new(id), state),
            Named::Surface(id) => self.surfaces.set_load_state(&Handle::new(id), state),
            Named::Computed(id) => self.descriptions.set_load_state(&Handle::new(id), state),
        }
    }

    /// Sets an asset to failed, and writes the one line to the log: the state keeps the asset
    /// from being read again (REQ-ASSET-008).
    fn fail(&mut self, named: Named, file: &str, reason: String) {
        let kind = match named {
            Named::Model(_) => "model",
            Named::Image(_) => "texture",
            Named::Sky(_) => "sky picture",
            Named::Font(_) => "font",
            Named::Sound(_) | Named::Stream(_) => "sound",
            Named::Sheet(_) => "sheet",
            Named::Tiles(_) => "tiles",
            Named::Surface(_) => "surface",
            Named::Computed(_) => "sound description",
        };
        log::error!("Failed to load the {kind} '{file}': {reason}");
        self.set_state(named, LoadState::Failed(reason));
    }
}

/// The textures of a file that one of its materials shows.
pub(crate) fn used_textures(scene: &Model) -> Vec<usize> {
    let of_material = |material: &vibe_assets::ModelMaterial| {
        vibe_assets::TextureSlot::ALL.map(|slot| material.applied_texture(slot))
    };
    let used = scene.materials.iter().flat_map(of_material);
    used.flatten().collect()
}

/// The name of a file: its path against the asset root. A file outside the root keeps its
/// path.
pub(crate) fn name_under(root: &AssetRoot, file: &Path) -> String {
    let name = file.strip_prefix(root.folder()).unwrap_or(file);
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-059, criterion 4
    #[test]
    fn only_a_luminance_is_taken_from_the_settings() {
        let with = |luminance| ImportSettings {
            emissive_luminance: luminance,
            ..Default::default()
        };
        let taken = |luminance| emissive_luminance(&with(luminance), "lamp.gltf");
        assert_eq!(taken(Some(250.0)), Some(250.0));
        assert_eq!(taken(Some(0.0)), Some(0.0));
        assert_eq!(taken(None), None);
        assert_eq!(taken(Some(-1.0)), None);
        assert_eq!(taken(Some(f32::NAN)), None);
        assert_eq!(taken(Some(f32::INFINITY)), None);
    }

    // REQ-RND-155, criterion 2
    #[test]
    fn req_rnd_155_only_sizes_that_get_smaller_are_taken_from_the_settings() {
        let taken = |sizes: Option<Vec<f32>>| {
            let settings = ImportSettings {
                lod_sizes: sizes,
                ..Default::default()
            };
            level_sizes(settings, "tree.glb")
        };
        assert_eq!(taken(Some(vec![0.4, 0.1])), [0.4, 0.1]);
        assert!(taken(None).is_empty());
        assert!(taken(Some(vec![0.1, 0.4])).is_empty());
    }
}
