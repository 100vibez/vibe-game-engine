//! The build step that writes runtime scenes into a pack (REQ-SCENE-026), with the stamp
//! of what they were built with (REQ-SCENE-029). It builds again only what changed
//! (REQ-SCENE-030). A scene that is named as a world is written in parts (REQ-SCENE-036).

mod read;
mod units;
mod worlds;

use std::collections::HashMap;
use std::fmt;
use std::io::{self, Seek, Write};
use std::path::{Path, PathBuf};

use units::part_units;
use vibe_assets::{
    build_asset_pack, build_asset_pack_files, AssetPackError, AssetPackReport, AssetPath,
    AssetReader, AssetRoot,
};
use vibe_scene::{
    BuiltScene, ComponentRegistry, GridSettings, KeptAsText, KeptScenes, ModelBoxes, RuntimeScene,
    SceneError, SceneSources, SceneStamp, SpawnWarning,
};

pub use read::{PackedSceneError, PackedWorld, ScenePack};
pub use units::{LargestUnit, PartUnits, UnitEntity, UnitJoin, UnitPart, UnitRoot};
pub use worlds::BuiltWorldReport;

/// The name under which a pack of scenes has its stamp (REQ-SCENE-029). No scene of a pack
/// has this name.
pub const SCENE_STAMP_NAME: &str = "scenes.vstamp";

/// How the build step of scenes works.
#[derive(Clone, Debug, Default)]
pub struct ScenePackSettings {
    /// Whether a warning stops the build. Without it, the warnings are returned with the
    /// report and the pack is written.
    pub warnings_are_errors: bool,
    /// The folder where the build step keeps the runtime scenes that it built, each with a
    /// record of what it was made from (REQ-SCENE-030). With it, a scene is built again
    /// only when its text, a source that it uses, a component type that it uses or the
    /// build step changed, and the pack has the same bytes as without it. The folder can be
    /// deleted; the next build then builds every scene. Without a folder every scene is
    /// built every time.
    pub kept_in: Option<PathBuf>,
    /// Whether every scene is built, also one that the folder has. The folder is written
    /// again.
    pub build_every_scene: bool,
    /// The names of the scenes that are built as worlds (REQ-SCENE-036). A world is in the
    /// pack in parts: a header, the part that is always loaded, and one part for each cell
    /// that has content. [`ScenePack::world`] reads it. A name that is also among the
    /// scenes of the build is a world. The folder of `kept_in` keeps nothing of a world: a
    /// world is built every time.
    pub worlds: Vec<String>,
    /// The grid of the worlds.
    pub grid: GridSettings,
    /// What gives the box of a model file, for an entity of a world whose mesh comes from
    /// a file: [`model_boxes`](crate::model_boxes). The same reader checks model colliders
    /// of normal scenes. Without it, a world with such an entity is not built; normal
    /// scenes use the current asset root.
    pub models: Option<ModelBoxes>,
}

/// What the build step found in one scene.
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltSceneReport {
    /// The name of the scene, in its one spelling. The pack has the runtime scene under it.
    pub name: String,
    /// What the spawner would report for the text scene.
    pub warnings: Vec<SpawnWarning>,
    /// The components that are carried as text though their type has a binary encoding.
    pub kept_as_text: Vec<KeptAsText>,
    /// Whether the scene was built in this build. `false` for a scene that was kept from
    /// an earlier build ([`ScenePackSettings::kept_in`]); its warnings are those of the
    /// build that made it.
    pub built: bool,
}

/// What [`build_scene_pack`] wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct ScenePackReport {
    /// The scenes of the pack, each once, in the order of their names.
    pub scenes: Vec<BuiltSceneReport>,
    /// The worlds of the pack, each once, in the order of their names.
    pub worlds: Vec<BuiltWorldReport>,
    /// The units of each scene, and of each part of each world: the part that is always
    /// loaded and each cell of the header, in the order of the names of the parts in the
    /// pack (REQ-SCENE-055). The size of a unit never stops a build.
    pub units: Vec<PartUnits>,
    /// What the scenes were built with. The pack has it under [`SCENE_STAMP_NAME`], and
    /// [`ScenePack`] checks it when the pack is opened.
    pub stamp: SceneStamp,
    /// The size and the id of the pack.
    pub pack: AssetPackReport,
}

/// Why a pack of scenes was not written.
#[derive(Debug)]
pub enum ScenePackError {
    /// A scene cannot be read or is not valid. It is the error of the spawner.
    Scene {
        /// The name of the scene, in its one spelling.
        scene: String,
        /// What is wrong with it.
        error: SceneError,
    },
    /// Scenes have warnings, and [`ScenePackSettings::warnings_are_errors`] is set. Every
    /// scene with a warning is here.
    Warnings(Vec<BuiltSceneReport>),
    /// A scene has a name that the pack keeps for something else: for its stamp,
    /// [`SCENE_STAMP_NAME`], or for a part of a world of the same build.
    ReservedName(String),
    /// The pack cannot be written.
    Pack(AssetPackError),
}

impl fmt::Display for ScenePackError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scene { scene, error } => {
                write!(out, "The scene '{scene}' cannot be built: {error}")
            }
            Self::Warnings(scenes) => {
                write!(
                    out,
                    "The scenes have warnings, and the build stops for them:"
                )?;
                let warnings = scenes.iter().flat_map(|scene| {
                    let of_scene = scene.warnings.iter();
                    of_scene.map(move |warning| (&scene.name, warning))
                });
                for (scene, warning) in warnings {
                    write!(out, "\n  scene '{scene}': {warning}")?;
                }
                Ok(())
            }
            Self::ReservedName(name) => write!(
                out,
                "A scene cannot have the name '{name}': the pack keeps it for its stamp or for \
                 a part of a world"
            ),
            Self::Pack(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for ScenePackError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Scene { error, .. } => Some(error),
            Self::Pack(error) => Some(error),
            Self::Warnings(_) | Self::ReservedName(_) => None,
        }
    }
}

/// What a pack gets, before it is written: the bytes of each entry under its name, and the
/// runtime scenes that the stamp is made of.
#[derive(Default)]
struct Entries {
    names: Vec<String>,
    bytes: HashMap<String, Vec<u8>>,
    scenes: Vec<RuntimeScene>,
}

impl Entries {
    /// Adds an entry. A name that the pack already has is refused.
    fn add(&mut self, name: String, bytes: Vec<u8>) -> Result<(), ScenePackError> {
        if name == SCENE_STAMP_NAME || self.bytes.contains_key(&name) {
            return Err(ScenePackError::ReservedName(name));
        }
        self.names.push(name.clone());
        self.bytes.insert(name, bytes);
        Ok(())
    }
}

/// The scenes and the worlds of a build and their stamp, before a pack is written.
pub(crate) struct Built {
    scenes: Vec<BuiltSceneReport>,
    worlds: Vec<BuiltWorldReport>,
    units: Vec<PartUnits>,
    stamp: SceneStamp,
    entries: Entries,
}

impl Built {
    /// The names of what the pack gets, and a reader that gives the bytes of each name,
    /// for the function that writes a pack.
    fn names_and_reader(&mut self) -> (Vec<String>, AssetReader) {
        let names = std::mem::take(&mut self.entries.names);
        let bytes = std::mem::take(&mut self.entries.bytes);
        let reader = AssetReader::new(move |file: &Path| {
            let found = file.to_str().and_then(|name| bytes.get(name));
            found.cloned().ok_or_else(|| io::ErrorKind::NotFound.into())
        });
        (names, reader)
    }

    /// Writes the pack file `pack` and the index file `index`, as
    /// [`build_scene_pack_files`] does. Nothing of a scene can fail here: only the writing.
    pub(crate) fn write_files(
        mut self,
        pack: &Path,
        index: &Path,
    ) -> Result<ScenePackReport, ScenePackError> {
        let (names, reader) = self.names_and_reader();
        let pack = build_asset_pack_files(&AssetRoot::new(""), &reader, &names, pack, index);
        Ok(self.report(pack.map_err(ScenePackError::Pack)?))
    }

    /// The report of the build, with what the pack says of itself.
    fn report(self, pack: AssetPackReport) -> ScenePackReport {
        ScenePackReport {
            scenes: self.scenes,
            worlds: self.worlds,
            units: self.units,
            stamp: self.stamp,
            pack,
        }
    }
}

/// Builds the runtime scene of one name, or takes the one that the folder of the settings
/// has kept: the scene, its bytes, and whether it was built now.
fn build_one(
    name: &str,
    sources: &SceneSources,
    registry: &ComponentRegistry,
    kept: Option<&mut KeptScenes>,
    every_scene: bool,
) -> Result<(BuiltScene, Vec<u8>, bool), SceneError> {
    let Some(kept) = kept else {
        let scene = RuntimeScene::build(&sources.read(name)?, sources, registry)?;
        let bytes = scene.scene.to_bytes()?;
        return Ok((scene, bytes, true));
    };
    let scene = if every_scene {
        kept.build_again(name, sources, registry)?
    } else {
        kept.build(name, sources, registry)?
    };
    Ok((scene.scene, scene.bytes, scene.built_now))
}

/// Builds the runtime scene of each name, in the order of the names.
fn build_scenes(
    names: Vec<String>,
    sources: &SceneSources,
    registry: &ComponentRegistry,
    settings: &ScenePackSettings,
    (entries, units): (&mut Entries, &mut Vec<PartUnits>),
) -> Result<Vec<BuiltSceneReport>, ScenePackError> {
    let mut reports = Vec::with_capacity(names.len());
    let mut kept = settings.kept_in.as_ref().map(KeptScenes::in_folder);
    let defaults = crate::model_boxes(
        &vibe_assets::AssetRoot::default(),
        &vibe_assets::AssetReader::default(),
    );
    let models = settings.models.as_ref().unwrap_or(&defaults);
    for name in names {
        let fail = |error| ScenePackError::Scene {
            scene: name.clone(),
            error,
        };
        let document = sources.read(&name).map_err(fail)?;
        vibe_scene::EntityBoxes::check_placed_models(&document, sources, registry, models)
            .map_err(fail)?;
        let every_scene = settings.build_every_scene;
        let one = build_one(&name, sources, registry, kept.as_mut(), every_scene);
        let failed = |error| ScenePackError::Scene {
            scene: name.clone(),
            error,
        };
        let (scene, of_scene, built) = one.map_err(failed)?;
        let of_units = part_units(&name, name.clone(), UnitPart::Scene, &scene.scene);
        units.push(of_units.map_err(failed)?);
        entries.add(name.clone(), of_scene)?;
        entries.scenes.push(scene.scene);
        reports.push(BuiltSceneReport {
            name,
            warnings: scene.warnings,
            kept_as_text: scene.kept_as_text,
            built,
        });
    }
    Ok(reports)
}

/// The scenes and the worlds that have a warning, as the error of a build that stops for
/// warnings has them.
fn with_warnings(
    scenes: &[BuiltSceneReport],
    worlds: &[BuiltWorldReport],
) -> Vec<BuiltSceneReport> {
    let worlds = worlds.iter().map(|world| BuiltSceneReport {
        name: world.name.clone(),
        warnings: world.warnings.clone(),
        kept_as_text: world.kept_as_text.clone(),
        built: true,
    });
    let all = scenes.iter().cloned().chain(worlds);
    all.filter(|scene| !scene.warnings.is_empty()).collect()
}

/// Builds the runtime scene of each name, and each world of the settings. No pack is
/// written.
pub(crate) fn build<N: AsRef<str>>(
    names: &[N],
    sources: &SceneSources,
    registry: &ComponentRegistry,
    settings: &ScenePackSettings,
) -> Result<Built, ScenePackError> {
    // Each name in its one spelling: a scene is read by it, and it is its name in the pack.
    let spelled = |given: &str| AssetPath::new(given).as_str().to_owned();
    let mut worlds: Vec<String> = settings.worlds.iter().map(|name| spelled(name)).collect();
    worlds.sort();
    worlds.dedup();
    let mut names: Vec<String> = names.iter().map(|name| spelled(name.as_ref())).collect();
    names.sort();
    names.dedup();
    names.retain(|name| worlds.binary_search(name).is_err());
    let mut all = names.iter().chain(&worlds);
    if let Some(reserved) = all.find(|name| *name == SCENE_STAMP_NAME) {
        return Err(ScenePackError::ReservedName(reserved.clone()));
    }
    let mut entries = Entries::default();
    let mut units = Vec::new();
    let into = (&mut entries, &mut units);
    let scenes = build_scenes(names, sources, registry, settings, into)?;
    let built = |name: &String| {
        let into = (&mut entries, &mut units);
        worlds::build(name, sources, registry, settings, into)
    };
    let worlds: Vec<BuiltWorldReport> = worlds.iter().map(built).collect::<Result<_, _>>()?;
    // The parts of each world, with the scenes, in the order of their names.
    units.sort_by(|one, other| one.entry.cmp(&other.entry));
    if settings.warnings_are_errors {
        let stopped = with_warnings(&scenes, &worlds);
        if !stopped.is_empty() {
            return Err(ScenePackError::Warnings(stopped));
        }
    }
    let stamp = SceneStamp::of(registry, &entries.scenes);
    let text = stamp.to_json().map_err(|error| ScenePackError::Scene {
        scene: SCENE_STAMP_NAME.to_owned(),
        error,
    })?;
    entries.names.push(SCENE_STAMP_NAME.to_owned());
    let stamp_bytes = text.into_bytes();
    entries
        .bytes
        .insert(SCENE_STAMP_NAME.to_owned(), stamp_bytes);
    Ok(Built {
        scenes,
        worlds,
        units,
        stamp,
        entries,
    })
}

/// Builds a runtime scene for each name and writes them into one pack and its index.
///
/// Each name is brought to the one spelling of an asset name; a name that is given twice is
/// one scene. The scene is read from `sources` by that name and built with `registry`, as
/// `RuntimeScene::build` of `vibe_engine::scene` does. A game calls this with its own
/// registry, so that its own component types are built. The pack has each runtime scene
/// under the name of its text scene. The index says that an entry is a scene when its name
/// ends in `.vscene`.
///
/// The pack also has the stamp of the scenes, under [`SCENE_STAMP_NAME`]: the version of
/// the runtime form, the encoding, and the fields of each component type that a scene
/// uses. [`ScenePack`] reads the pack, and refuses it when the program has other types.
///
/// A scene that [`ScenePackSettings::worlds`] names is built as a world: the pack has its
/// header under the name of the text scene, and its parts under names that begin with that
/// name. The report has the units and the cells of each world.
///
/// Every scene is built before the first byte is written. The same scenes, sources and
/// registry give the same bytes.
///
/// # Errors
///
/// [`ScenePackError::Scene`] for the first scene that cannot be read or is not valid,
/// [`ScenePackError::Warnings`] when a scene has a warning and the settings say that a
/// warning is an error, [`ScenePackError::ReservedName`] for a scene with the name of the
/// stamp, and [`ScenePackError::Pack`] when the pack cannot be written.
pub fn build_scene_pack<N: AsRef<str>>(
    names: &[N],
    sources: &SceneSources,
    registry: &ComponentRegistry,
    settings: ScenePackSettings,
    pack: impl Write + Seek,
    index: impl Write,
) -> Result<ScenePackReport, ScenePackError> {
    let mut built = build(names, sources, registry, &settings)?;
    let (names, reader) = built.names_and_reader();
    let pack = build_asset_pack(&AssetRoot::new(""), &reader, &names, pack, index);
    Ok(built.report(pack.map_err(ScenePackError::Pack)?))
}

/// Builds a runtime scene for each name, as [`build_scene_pack`] does, and writes the pack
/// file `pack` and the index file `index`.
///
/// The files are written beside the old ones and take their place only when the build is
/// done. After an error the files that were there are as they were.
///
/// # Errors
///
/// Those of [`build_scene_pack`].
pub fn build_scene_pack_files<N: AsRef<str>>(
    names: &[N],
    sources: &SceneSources,
    registry: &ComponentRegistry,
    settings: ScenePackSettings,
    pack: &Path,
    index: &Path,
) -> Result<ScenePackReport, ScenePackError> {
    build(names, sources, registry, &settings)?.write_files(pack, index)
}
