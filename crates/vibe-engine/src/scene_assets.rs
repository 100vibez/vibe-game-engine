//! The assets that scenes name, for the build step that writes them into a pack
//! (REQ-ASSET-012, criterion 2).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use uuid::Uuid;
use vibe_assets::{
    build_asset_pack_files, AssetPackError, AssetPackReport, AssetPath, AssetReader, AssetRoot,
    GltfLoader,
};
use vibe_audio::{AudioSource, Surface};
use vibe_renderer::{Material, Mesh, MeshSource, Skybox, Sprite, TextInWorld, TextOnScreen};
use vibe_scene::{EntityData, SceneError, SceneSources};

use crate::asset_handles::pictures_of;
use crate::asset_loader::{name_under, read_sheet, used_textures};
use crate::sprite_animation::SpriteAnimation;
use crate::tile_layer::TileLayer;
use crate::ui::Menu;

/// Why the assets of scenes could not be listed or written into a pack.
#[derive(Debug)]
pub enum SceneAssetsError {
    /// A scene could not be read, or is not valid.
    Scene {
        /// The path of the scene, as it was given.
        scene: String,
        /// What is wrong with it.
        error: SceneError,
    },
    /// The file of an asset that a scene names could not be read.
    Asset {
        /// The name of the asset, in its one spelling.
        name: String,
        /// Where the name comes from.
        from: NamedBy,
        /// What the reader or the decoder of the model said.
        error: String,
    },
    /// The pack could not be built, for a reason that is not a file of a scene.
    Pack(AssetPackError),
}

impl fmt::Display for SceneAssetsError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scene { scene, error } => {
                write!(out, "The scene '{scene}' cannot be used: {error}")
            }
            Self::Asset { name, from, error } => write!(
                out,
                "The asset '{name}', which the entity '{}' ({}) of the scene '{}' names, \
                 cannot be read: {error}",
                from.entity_name, from.entity, from.scene
            ),
            Self::Pack(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for SceneAssetsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Scene { error, .. } => Some(error),
            Self::Pack(error) => Some(error),
            Self::Asset { .. } => None,
        }
    }
}

/// The entity of a scene that names an asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedBy {
    /// The path of the scene that was given to the build step. For an entity of an
    /// instance, it is the scene that the instance is in, directly or through others.
    pub scene: String,
    /// The id of the entity, as it is spawned.
    pub entity: Uuid,
    /// The name of the entity.
    pub entity_name: String,
}

/// The assets that a list of scenes names.
///
/// [`assets_of_scenes`] makes it. [`SceneAssets::build_pack_files`] writes them into a pack.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SceneAssets {
    /// Each name in its one spelling, with the first entity that names it.
    names: BTreeMap<String, NamedBy>,
}

impl SceneAssets {
    /// The names of the assets, each once and in its one spelling, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.keys().map(String::as_str)
    }

    /// The first entity that names an asset. For a file that a model or a sheet names, it is
    /// the entity that names the model or the sheet.
    #[must_use]
    pub fn named_by(&self, name: &str) -> Option<&NamedBy> {
        self.names.get(AssetPath::new(name).as_str())
    }

    /// Writes these assets, and those of `more`, into the pack file `pack` and the index
    /// file `index`, as `vibe_engine::assets::build_asset_pack_files` does.
    ///
    /// `more` is for the assets that no component of the engine names: those that the code
    /// of the game names, or a component type of the game.
    ///
    /// # Errors
    ///
    /// [`SceneAssetsError::Asset`] for a file of a scene that cannot be read, with the
    /// scene and the entity that name it, and [`SceneAssetsError::Pack`] for every other
    /// reason.
    pub fn build_pack_files<N: AsRef<str>>(
        &self,
        root: &AssetRoot,
        reader: &AssetReader,
        more: &[N],
        pack: &Path,
        index: &Path,
    ) -> Result<AssetPackReport, SceneAssetsError> {
        let more = more.iter().map(AsRef::as_ref);
        let names: Vec<&str> = self.names().chain(more).collect();
        let built = build_asset_pack_files(root, reader, &names, pack, index);
        built.map_err(|error| match error {
            AssetPackError::Asset { name, file, error } => {
                // The settings of an asset come into the pack with the asset.
                let of = name.strip_suffix(".vmeta").unwrap_or(&name);
                match self.names.get(&name).or_else(|| self.names.get(of)) {
                    Some(from) => SceneAssetsError::Asset {
                        from: from.clone(),
                        name,
                        error: error.to_string(),
                    },
                    None => SceneAssetsError::Pack(AssetPackError::Asset { name, file, error }),
                }
            }
            error => SceneAssetsError::Pack(error),
        })
    }

    fn add(&mut self, name: &str, from: &NamedBy) {
        let name = AssetPath::new(name).as_str().to_owned();
        self.names.entry(name).or_insert_with(|| from.clone());
    }
}

/// Finds the assets that the scenes name: every model, picture, sky picture, font, sound,
/// sheet, file of tiles and file of a surface that a `Mesh`, a `Material`, a `Sprite`, a
/// `SpriteAnimation`, a `TileLayer`, a `Skybox`, a `TextOnScreen`, a `TextInWorld`, an
/// `AudioSource` or a `Surface` of an entity names, every file that such a model names as a file of its own (a buffer, and a picture that
/// one of its materials shows), and the picture of every such sheet.
///
/// Each scene is read from `sources`, with the entities of its instances put in and their
/// changes applied, as the spawner does. Only the entities that are spawned count: one
/// that is not enabled, or is under one that is not, names no asset here. Each model and each
/// sheet is read through `reader` against `root`, to find its files.
///
/// Not found: an asset that a component type of the game names, and one that only the
/// code of the game names. Data of a component that its type cannot read is passed over;
/// the spawner gives a warning for it.
///
/// # Errors
///
/// [`SceneAssetsError::Scene`] for a scene that cannot be read or is not valid, and
/// [`SceneAssetsError::Asset`] for a model or a sheet that cannot be read.
pub fn assets_of_scenes<S: AsRef<str>>(
    scenes: &[S],
    sources: &SceneSources,
    root: &AssetRoot,
    reader: &AssetReader,
) -> Result<SceneAssets, SceneAssetsError> {
    let mut assets = SceneAssets::default();
    let mut models: BTreeMap<String, NamedBy> = BTreeMap::new();
    let mut sheets: BTreeMap<String, NamedBy> = BTreeMap::new();
    for scene in scenes {
        let scene = scene.as_ref();
        let failed = |error| SceneAssetsError::Scene {
            scene: scene.to_owned(),
            error,
        };
        let document = sources.read(scene).map_err(failed)?;
        let (document, _) = document
            .without_instances_reporting(sources)
            .map_err(failed)?;
        document.validate().map_err(failed)?;
        for entity in document.spawned_entities() {
            let from = NamedBy {
                scene: scene.to_owned(),
                entity: entity.id,
                entity_name: entity.name.clone(),
            };
            for model in [model_of(entity), collider_model_of(entity)]
                .into_iter()
                .flatten()
            {
                let model = AssetPath::new(model).as_str().to_owned();
                models.entry(model).or_insert_with(|| from.clone());
            }
            for sheet in sheets_of(entity) {
                let sheet = AssetPath::new(sheet).as_str().to_owned();
                sheets.entry(sheet).or_insert_with(|| from.clone());
            }
            for file in files_named_by(entity) {
                assets.add(&file, &from);
            }
        }
    }
    for (model, from) in models {
        for file in files_of_model(&model, root, reader, &from)? {
            assets.add(&file, &from);
        }
        assets.add(&model, &from);
    }
    for (sheet, from) in sheets {
        assets.add(&picture_of_sheet(&sheet, root, reader, &from)?, &from);
        assets.add(&sheet, &from);
    }
    Ok(assets)
}

/// The model that the `Mesh` of an entity names.
fn model_of(entity: &EntityData) -> Option<String> {
    let mesh: Mesh = entity.get_component("Mesh")?.to_value().ok()?;
    match mesh.source {
        MeshSource::Asset(model) => Some(model),
        MeshSource::Primitive(_) => None,
    }
}

/// A collider may name a model independently of the visible mesh.
fn collider_model_of(entity: &EntityData) -> Option<String> {
    let collider: vibe_physics::Collider = entity.get_component("Collider")?.to_value().ok()?;
    let (model, _) = collider.shape.model_shape()?;
    model.model.clone().or_else(|| model_of(entity))
}

/// The sheets that the `SpriteAnimation` and the `TileLayer` of an entity name.
fn sheets_of(entity: &EntityData) -> Vec<String> {
    let animation = entity.get_component("SpriteAnimation");
    let animation = animation.and_then(|data| data.to_value::<SpriteAnimation>().ok());
    let layer = tile_layer_of(entity);
    let sheets = animation.map(|animation| animation.sheet);
    let sheets = sheets.into_iter().chain(layer.map(|layer| layer.sheet));
    sheets.filter(|sheet| !sheet.trim().is_empty()).collect()
}

fn tile_layer_of(entity: &EntityData) -> Option<TileLayer> {
    entity.get_component("TileLayer")?.to_value().ok()
}

/// The picture that a sheet names.
fn picture_of_sheet(
    sheet: &str,
    root: &AssetRoot,
    reader: &AssetReader,
    from: &NamedBy,
) -> Result<String, SceneAssetsError> {
    let bytes = reader.read(root.file_of(sheet));
    let read = bytes.map_err(|error| error.to_string());
    let read = read.and_then(|bytes| read_sheet(&bytes));
    let read = read.map_err(|error| SceneAssetsError::Asset {
        name: sheet.to_owned(),
        from: from.clone(),
        error,
    })?;
    Ok(read.picture().to_owned())
}

/// The pictures that the `Material`, the `Sprite` and the `Skybox` of an entity name, the font
/// that its `TextOnScreen`, its `TextInWorld` and its `Menu` name, the tiles that its
/// `TileLayer` names, the sound that its `AudioSource` names, and the file of its `Surface`.
fn files_named_by(entity: &EntityData) -> Vec<String> {
    let mut files = Vec::new();
    let material = entity.get_component("Material");
    if let Some(material) = material.and_then(|data| data.to_value::<Material>().ok()) {
        let named = pictures_of(&material).into_iter().flatten();
        files.extend(named.map(str::to_owned));
    }
    let sprite = entity.get_component("Sprite");
    if let Some(sprite) = sprite.and_then(|data| data.to_value::<Sprite>().ok()) {
        files.extend(sprite.picture);
    }
    let sky = entity.get_component("Skybox");
    if let Some(sky) = sky.and_then(|data| data.to_value::<Skybox>().ok()) {
        files.extend(sky.picture);
    }
    let text = entity.get_component("TextOnScreen");
    if let Some(text) = text.and_then(|data| data.to_value::<TextOnScreen>().ok()) {
        files.extend(text.look.font);
    }
    let text = entity.get_component("TextInWorld");
    if let Some(text) = text.and_then(|data| data.to_value::<TextInWorld>().ok()) {
        files.extend(text.look.font);
    }
    let menu = entity.get_component("Menu");
    if let Some(menu) = menu.and_then(|data| data.to_value::<Menu>().ok()) {
        files.extend(menu.look.text.font);
    }
    let layer = tile_layer_of(entity).map(|layer| layer.map);
    files.extend(layer.filter(|map| !map.trim().is_empty()));
    let source = entity.get_component("AudioSource");
    if let Some(source) = source.and_then(|data| data.to_value::<AudioSource>().ok()) {
        files.extend(Some(source.sound).filter(|sound| !sound.trim().is_empty()));
    }
    let surface = entity.get_component("Surface");
    if let Some(surface) = surface.and_then(|data| data.to_value::<Surface>().ok()) {
        files.extend(Some(surface.file).filter(|file| !file.trim().is_empty()));
    }
    files
}

/// The files that a model names as files of its own, by their names under the root: the
/// buffers that the loader reads with the model, and the pictures that its materials show.
fn files_of_model(
    model: &str,
    root: &AssetRoot,
    reader: &AssetReader,
    from: &NamedBy,
) -> Result<Vec<String>, SceneAssetsError> {
    let read: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
    let noting = {
        let (read, reader) = (Arc::clone(&read), reader.clone());
        AssetReader::new(move |file| {
            let mut read = read.lock().unwrap_or_else(PoisonError::into_inner);
            read.push(file.to_owned());
            reader.read(file)
        })
    };
    let file = root.file_of(model);
    let scene = GltfLoader::load_with(&noting, &file).map_err(|error| SceneAssetsError::Asset {
        name: model.to_owned(),
        from: from.clone(),
        error: error.to_string(),
    })?;
    let used = used_textures(&scene);
    let pictures = scene.textures.iter().enumerate();
    let pictures = pictures.filter(|(index, _)| used.contains(index));
    let pictures = pictures.filter_map(|(_, texture)| texture.path.clone());
    let read = std::mem::take(&mut *read.lock().unwrap_or_else(PoisonError::into_inner));
    let files = read.into_iter().chain(pictures);
    Ok(files.map(|file| name_under(root, &file)).collect())
}
