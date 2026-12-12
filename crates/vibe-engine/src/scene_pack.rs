//! The build step that writes runtime scenes into a pack (REQ-SCENE-026), with the stamp
//! of what they were built with (REQ-SCENE-029). It builds again only what changed
//! (REQ-SCENE-030).

mod read;

use std::collections::HashMap;
use std::fmt;
use std::io::{self, Seek, Write};
use std::path::{Path, PathBuf};

use vibe_assets::{
    build_asset_pack, build_asset_pack_files, AssetPackError, AssetPackReport, AssetPath,
    AssetReader, AssetRoot,
};
use vibe_scene::{
    BuiltScene, ComponentRegistry, KeptAsText, KeptScenes, RuntimeScene, SceneError, SceneSources,
    SceneStamp, SpawnWarning,
};

pub use read::{PackedSceneError, ScenePack};

/// The name under which a pack of scenes has its stamp (REQ-SCENE-029). No scene of a pack
/// has this name.
pub const SCENE_STAMP_NAME: &str = "scenes.vstamp";

/// How the build step of scenes works.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    /// A scene has the name that the pack keeps for its stamp, [`SCENE_STAMP_NAME`].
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
                "A scene cannot have the name '{name}': the pack keeps it for its stamp"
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

/// The runtime scenes of a build and their stamp, as bytes, before a pack is written.
struct Built {
    reports: Vec<BuiltSceneReport>,
    stamp: SceneStamp,
    bytes: HashMap<String, Vec<u8>>,
}

impl Built {
    /// The names of what the pack gets: the scenes and the stamp.
    fn names(&self) -> Vec<String> {
        let scenes = self.reports.iter().map(|scene| scene.name.as_str());
        let names = scenes.chain([SCENE_STAMP_NAME]);
        names.map(str::to_owned).collect()
    }

    /// A reader that gives the bytes of each runtime scene and of the stamp under its
    /// name, for the function that writes a pack.
    fn into_reader(self) -> (Vec<BuiltSceneReport>, SceneStamp, AssetReader) {
        let bytes = self.bytes;
        let reader = AssetReader::new(move |file: &Path| {
            let found = file.to_str().and_then(|name| bytes.get(name));
            found.cloned().ok_or_else(|| io::ErrorKind::NotFound.into())
        });
        (self.reports, self.stamp, reader)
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

/// Builds the runtime scene of each name. No pack is written.
fn build<N: AsRef<str>>(
    names: &[N],
    sources: &SceneSources,
    registry: &ComponentRegistry,
    settings: &ScenePackSettings,
) -> Result<Built, ScenePackError> {
    // Each name in its one spelling: a scene is read by it, and it is its name in the pack.
    let spelled = |given: &N| AssetPath::new(given.as_ref()).as_str().to_owned();
    let mut names: Vec<String> = names.iter().map(spelled).collect();
    names.sort();
    names.dedup();
    if let Some(reserved) = names.iter().find(|name| *name == SCENE_STAMP_NAME) {
        return Err(ScenePackError::ReservedName(reserved.clone()));
    }
    let mut reports = Vec::with_capacity(names.len());
    let mut scenes = Vec::with_capacity(names.len());
    let mut bytes = HashMap::with_capacity(names.len() + 1);
    let mut kept = settings.kept_in.as_ref().map(KeptScenes::in_folder);
    for name in names {
        let every_scene = settings.build_every_scene;
        let one = build_one(&name, sources, registry, kept.as_mut(), every_scene);
        let (scene, of_scene, built) = one.map_err(|error| ScenePackError::Scene {
            scene: name.clone(),
            error,
        })?;
        bytes.insert(name.clone(), of_scene);
        scenes.push(scene.scene);
        reports.push(BuiltSceneReport {
            name,
            warnings: scene.warnings,
            kept_as_text: scene.kept_as_text,
            built,
        });
    }
    if settings.warnings_are_errors {
        let with_warnings = |scene: &BuiltSceneReport| !scene.warnings.is_empty();
        let stopped: Vec<_> = reports.iter().filter(|s| with_warnings(s)).collect();
        if !stopped.is_empty() {
            let stopped = stopped.into_iter().cloned().collect();
            return Err(ScenePackError::Warnings(stopped));
        }
    }
    let stamp = SceneStamp::of(registry, &scenes);
    let text = stamp.to_json().map_err(|error| ScenePackError::Scene {
        scene: SCENE_STAMP_NAME.to_owned(),
        error,
    })?;
    bytes.insert(SCENE_STAMP_NAME.to_owned(), text.into_bytes());
    Ok(Built {
        reports,
        stamp,
        bytes,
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
    let built = build(names, sources, registry, &settings)?;
    let names = built.names();
    let (scenes, stamp, reader) = built.into_reader();
    let pack = build_asset_pack(&AssetRoot::new(""), &reader, &names, pack, index);
    let pack = pack.map_err(ScenePackError::Pack)?;
    Ok(ScenePackReport {
        scenes,
        stamp,
        pack,
    })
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
    let built = build(names, sources, registry, &settings)?;
    let names = built.names();
    let (scenes, stamp, reader) = built.into_reader();
    let pack = build_asset_pack_files(&AssetRoot::new(""), &reader, &names, pack, index);
    let pack = pack.map_err(ScenePackError::Pack)?;
    Ok(ScenePackReport {
        scenes,
        stamp,
        pack,
    })
}
