//! The assets that scenes name, for the build step that writes them into a pack
//! (REQ-ASSET-012, criterion 2).

mod find;
mod listed;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use uuid::Uuid;
use vibe_assets::{
    build_asset_pack_files_of_project, read_model, AssetPackError, AssetPackReport, AssetPath,
    AssetReader, AssetRoot,
};
use vibe_audio::{AudioSource, Surface};
use vibe_renderer::{
    Material, Mesh, MeshSource, Skybox, Sprite, TextInWorld, TextOnScreen, WaterDepth,
};
use vibe_scene::{EntityData, SceneError, SceneSources};

use crate::asset_handles::pictures_of;
use crate::asset_loader::{name_under, read_sheet, used_textures};
use crate::sprite_animation::SpriteAnimation;
use crate::tile_layer::TileLayer;
use crate::ui::Menu;

use find::Search;
pub(crate) use find::TypesOfTheGame;
pub(crate) use listed::ListOfTheGame;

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
    /// The file of an asset that the code of the game names could not be read.
    Listed {
        /// The name of the asset, in its one spelling.
        name: String,
        /// The name of the list that it comes from: `name` itself, or the model or the
        /// sheet that shows it.
        from: String,
        /// What the reader or the decoder of the model or the sheet said.
        error: String,
    },
    /// A name that the code of the game names is not a path against the asset root that
    /// stays under it: it is absolute, it begins with a drive of Windows (`C:`), or it leaves
    /// the root with `..`, also when it names a file under the root. A pack finds an asset by the text of its name, and such a name
    /// is another one than the path under the root, so a build cannot tell whether the game
    /// will ask for the asset by it.
    OutsideTheRoot {
        /// The name, as the game gave it.
        name: String,
        /// The folder of the asset root. It is empty for the working directory.
        root: PathBuf,
    },
    /// A name that the code of the game names is a scene (it ends in `.vscene`). The game
    /// of a build reads scenes from its pack of scenes only; in the pack of assets a scene
    /// would be bytes that nothing reads, and the assets that it names would not be found.
    ListedScene {
        /// The name, as the game gave it.
        name: String,
    },
    /// The pack could not be built, for a reason that is not a file of a scene or of the
    /// list of the game.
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
            Self::Listed { name, from, error } if name == from => write!(
                out,
                "The asset '{name}', which the code of the game names for the build, cannot \
                 be read: {error}"
            ),
            Self::Listed { name, from, error } => write!(
                out,
                "The asset '{name}' of '{from}', which the code of the game names for the \
                 build, cannot be read: {error}"
            ),
            Self::OutsideTheRoot { name, root } => write!(
                out,
                "The name '{name}', which the code of the game names for the build, is not a \
                 path under {}: it is absolute, begins with a drive, or leaves the folder. A build finds an \
                 asset by the text of its name, so it takes only the path of a file against \
                 that folder, such as 'Content/Models/Coin.gltf', which is the same name \
                 wherever the build is",
                folder_in_words(root)
            ),
            Self::ListedScene { name } => write!(
                out,
                "The name '{name}', which the code of the game names for the build, is a \
                 scene. A build takes its scenes from the scenes that it is given (for a \
                 project, every scene of its content folders) and writes them into its pack \
                 of scenes: keep the scene there, and take the name out of the list of assets"
            ),
            Self::Pack(error) => error.fmt(out),
        }
    }
}

/// The folder of an asset root, as an error says it.
fn folder_in_words(root: &Path) -> String {
    if root.as_os_str().is_empty() {
        return "the working directory, which is the asset root".to_owned();
    }
    format!("the folder of the asset root, '{}'", root.display())
}

impl std::error::Error for SceneAssetsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Scene { error, .. } => Some(error),
            Self::Pack(error) => Some(error),
            Self::Asset { .. }
            | Self::Listed { .. }
            | Self::OutsideTheRoot { .. }
            | Self::ListedScene { .. } => None,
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
    /// The absolute names that a scene has itself, by the scene and the name, with the first
    /// entity of the scene that has the name.
    absolute: BTreeMap<(String, String), NamedBy>,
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

    /// A warning for each absolute name that a scene has. The file is found on the computer
    /// that builds. The build then carries a path of that computer, and the scene cannot be
    /// built where the path is not there.
    pub(crate) fn warnings(&self) -> impl Iterator<Item = String> + '_ {
        self.absolute.iter().map(|((scene, name), from)| {
            format!(
                "scene '{scene}': the entity '{}' ({}) names the asset '{name}' by an absolute \
                 path, which is a path of this computer and goes into the build. A path against \
                 the folder of the project is the same on every computer.",
                from.entity_name, from.entity
            )
        })
    }

    /// Writes these assets, and those of `more`, into the pack file `pack` and the index
    /// file `index`, as `vibe_engine::assets::build_asset_pack_files` does.
    ///
    /// `more` is for the assets that no component of the engine names: those that the code
    /// of the game names, or a field that no component type declares as an asset. Each name
    /// is the path of a file against the asset root, and stays under it: an absolute name, one that begins with a
    /// drive of Windows and one that leaves the root are not taken, also when the file is under the root. The kind of
    /// a name is told by its ending only, as the build step tells a model: a model comes
    /// with the picture files that its materials show, and a sheet (a name that ends in
    /// `.vsheet`) with its picture, as those that a scene names. Every other name is the
    /// bytes of its file. A scene is not an asset of this list: scenes are given to the
    /// build step of scenes (`build_scene_pack_files`), which writes the pack that a game
    /// reads them from.
    ///
    /// The list is read and checked before any file is read for the pack, and every file
    /// is read before anything is written: after an error, files that were at `pack` and
    /// `index` are as they were.
    ///
    /// # Errors
    ///
    /// [`SceneAssetsError::Asset`] for a file of a scene that cannot be read, with the
    /// scene and the entity that name it. For `more`: [`SceneAssetsError::OutsideTheRoot`]
    /// for a name that is not a path under the asset root, [`SceneAssetsError::ListedScene`]
    /// for a scene, and [`SceneAssetsError::Listed`] for a file that cannot be read.
    /// [`SceneAssetsError::Pack`] for every other reason.
    pub fn build_pack_files<N: AsRef<str>>(
        &self,
        root: &AssetRoot,
        reader: &AssetReader,
        more: &[N],
        pack: &Path,
        index: &Path,
    ) -> Result<AssetPackReport, SceneAssetsError> {
        let more = ListOfTheGame::read(more, root, reader)?;
        self.write_pack_files(root, reader, (&more, &[]), pack, index)
    }

    /// [`SceneAssets::build_pack_files`] with a list that is read already, and with the
    /// identities of the scenes of the project.
    pub(crate) fn write_pack_files(
        &self,
        root: &AssetRoot,
        reader: &AssetReader,
        (more, scenes): (&ListOfTheGame, &[String]),
        pack: &Path,
        index: &Path,
    ) -> Result<AssetPackReport, SceneAssetsError> {
        let names: Vec<&str> = self.names().chain(more.names()).collect();
        let built = build_asset_pack_files_of_project(root, reader, &names, scenes, pack, index);
        built.map_err(|error| match error {
            AssetPackError::Asset { name, file, error } => {
                // The settings of an asset come into the pack with the asset.
                let asset = name.strip_suffix(".vmeta").unwrap_or(&name);
                let said = error.to_string();
                let of_scene = self.names.get(&name).or_else(|| self.names.get(asset));
                match of_scene {
                    Some(from) => unread(&name, from, said),
                    None if scenes.iter().any(|scene| scene == asset) => {
                        SceneAssetsError::Pack(AssetPackError::Asset { name, file, error })
                    }
                    // Every other name of the build is of the list.
                    None => more.unread(&name, asset, said),
                }
            }
            error => SceneAssetsError::Pack(error),
        })
    }

    /// The one spelling of a name that an entity has; for an identity, the path of its asset. An
    /// absolute name is noted, and on every system also one that begins with a drive of Windows,
    /// such as `C:/logo.png`.
    fn spelled(
        &mut self,
        given: &str,
        from: &NamedBy,
        root: &AssetRoot,
    ) -> Result<String, SceneAssetsError> {
        let name = root.path_of(given);
        let name = name.map_err(|problem| unread(given, from, problem.to_string()))?;
        let spelled = name.as_str().to_owned();
        let has_drive =
            matches!(spelled.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
        if name.is_absolute() || has_drive {
            let place = (from.scene.clone(), spelled.clone());
            self.absolute.entry(place).or_insert_with(|| from.clone());
        }
        Ok(spelled)
    }

    fn add(&mut self, name: &str, from: &NamedBy) {
        let name = AssetPath::new(name).as_str().to_owned();
        self.names.entry(name).or_insert_with(|| from.clone());
    }

    /// Adds the models that entities name, each with the picture files that it shows, and
    /// the sheets, each with its picture.
    fn add_with_pictures(
        &mut self,
        models: BTreeMap<String, NamedBy>,
        sheets: BTreeMap<String, NamedBy>,
        root: &AssetRoot,
        reader: &AssetReader,
    ) -> Result<(), SceneAssetsError> {
        for (model, from) in models {
            let files = files_of_model(&model, root, reader);
            for file in files.map_err(|error| unread(&model, &from, error))? {
                self.add(&file, &from);
            }
            self.add(&model, &from);
        }
        for (sheet, from) in sheets {
            let picture = picture_of_sheet(&sheet, root, reader);
            let picture = picture.map_err(|error| unread(&sheet, &from, error))?;
            self.add(&picture, &from);
            self.add(&sheet, &from);
        }
        Ok(())
    }
}

/// Finds the assets that the scenes name: every model, picture, sky picture, font, sound,
/// sheet, file of tiles and file of a surface that a `Mesh`, a `Material`, a `Sprite`, a
/// `SpriteAnimation`, a `TileLayer`, a `Skybox`, a `TextOnScreen`, a `TextInWorld`, an
/// `AudioSource` or a `Surface` of an entity names, every picture file that one of the materials
/// of such a model shows, and the picture of every such sheet. The buffers of a model are not
/// assets of their own: the build step writes them into the form of the model (REQ-ASSET-018).
///
/// Each scene is read from `sources`, with the entities of its instances put in and their
/// changes applied, as the spawner does. Only the entities that are spawned count: one
/// that is not enabled, or is under one that is not, names no asset here. Each model and each
/// sheet is read through `reader` against `root`, to find its files.
///
/// Not found: an asset that a component type of the game names, and one that only the
/// code of the game names. [`Game::build_packs`](crate::Game::build_packs) finds the first. The game gives these to [`SceneAssets::build_pack_files`] as its
/// list `more`. Data of a component that its type cannot read is passed over; the spawner
/// gives a warning for it.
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
    let nothing = TypesOfTheGame::default();
    assets_of_project(scenes, sources, (root, reader), &nothing)
}

/// [`assets_of_scenes`] for a game, whose component types `game` name assets too.
pub(crate) fn assets_of_project<S: AsRef<str>>(
    scenes: &[S],
    sources: &SceneSources,
    (root, reader): (&AssetRoot, &AssetReader),
    game: &TypesOfTheGame,
) -> Result<SceneAssets, SceneAssetsError> {
    let spelled = scenes.iter().map(|scene| AssetPath::new(scene.as_ref()));
    let mut search = Search {
        root,
        game,
        scenes: spelled.collect(),
        assets: SceneAssets::default(),
        models: BTreeMap::new(),
        sheets: BTreeMap::new(),
    };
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
            search.entity(entity, &from)?;
        }
    }
    let mut assets = search.assets;
    assets.add_with_pictures(search.models, search.sheets, root, reader)?;
    Ok(assets)
}

/// The error for a file that an entity of a scene names and that cannot be read.
fn unread(name: &str, from: &NamedBy, error: String) -> SceneAssetsError {
    SceneAssetsError::Asset {
        name: name.to_owned(),
        from: from.clone(),
        error,
    }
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

/// The picture that a sheet names, or why the sheet cannot be read.
fn picture_of_sheet(sheet: &str, root: &AssetRoot, reader: &AssetReader) -> Result<String, String> {
    let bytes = reader.read(root.file_of(sheet));
    let read = bytes.map_err(|error| error.to_string());
    let read = read.and_then(|bytes| read_sheet(&bytes))?;
    let picture = root.path_of(read.picture());
    let picture = picture.map_err(|problem| problem.to_string())?;
    Ok(picture.as_str().to_owned())
}

/// The pictures that the `Material`, `Sprite`, `Skybox` and `WaterDepth` of an entity name, the font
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
    let water = entity.get_component("WaterDepth");
    files.extend(water.and_then(|data| data.to_value::<WaterDepth>().ok()?.map));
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

/// The picture files that the materials of a model show, by their names under the root, or
/// why the model cannot be read.
fn files_of_model(
    model: &str,
    root: &AssetRoot,
    reader: &AssetReader,
) -> Result<Vec<String>, String> {
    let file = root.file_of(model);
    let scene = read_model(reader, &file).map_err(|error| error.to_string())?;
    let used = used_textures(&scene);
    let pictures = scene.textures.iter().enumerate();
    let pictures = pictures.filter(|(index, _)| used.contains(index));
    let pictures = pictures.filter_map(|(_, texture)| texture.path.as_deref());
    Ok(pictures.map(|file| name_under(root, file)).collect())
}
