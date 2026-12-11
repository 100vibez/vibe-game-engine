//! The build step that writes runtime scenes into a pack (REQ-SCENE-026).

use std::collections::HashMap;
use std::fmt;
use std::io::{self, Seek, Write};
use std::path::Path;

use vibe_assets::{
    build_asset_pack, build_asset_pack_files, AssetPackError, AssetPackReport, AssetPath,
    AssetReader, AssetRoot,
};
use vibe_scene::{
    ComponentRegistry, KeptAsText, RuntimeScene, SceneError, SceneSources, SpawnWarning,
};

/// How the build step of scenes works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScenePackSettings {
    /// Whether a warning stops the build. Without it, the warnings are returned with the
    /// report and the pack is written.
    pub warnings_are_errors: bool,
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
}

/// What [`build_scene_pack`] wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct ScenePackReport {
    /// The scenes of the pack, each once, in the order of their names.
    pub scenes: Vec<BuiltSceneReport>,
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
            Self::Pack(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for ScenePackError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Scene { error, .. } => Some(error),
            Self::Pack(error) => Some(error),
            Self::Warnings(_) => None,
        }
    }
}

/// The runtime scenes of a build, as bytes, before a pack is written.
struct Built {
    reports: Vec<BuiltSceneReport>,
    bytes: HashMap<String, Vec<u8>>,
}

impl Built {
    fn names(&self) -> Vec<&str> {
        let reports = self.reports.iter();
        reports.map(|scene| scene.name.as_str()).collect()
    }

    /// A reader that gives the bytes of each runtime scene under its name, for the function
    /// that writes a pack.
    fn into_reader(self) -> (Vec<BuiltSceneReport>, AssetReader) {
        let bytes = self.bytes;
        let reader = AssetReader::new(move |file: &Path| {
            let found = file.to_str().and_then(|name| bytes.get(name));
            found.cloned().ok_or_else(|| io::ErrorKind::NotFound.into())
        });
        (self.reports, reader)
    }
}

/// Builds the runtime scene of each name. Nothing is written.
fn build<N: AsRef<str>>(
    names: &[N],
    sources: &SceneSources,
    registry: &ComponentRegistry,
    settings: ScenePackSettings,
) -> Result<Built, ScenePackError> {
    // Each name in its one spelling: a scene is read by it, and it is its name in the pack.
    let spelled = |given: &N| AssetPath::new(given.as_ref()).as_str().to_owned();
    let mut names: Vec<String> = names.iter().map(spelled).collect();
    names.sort();
    names.dedup();
    let mut built = Built {
        reports: Vec::with_capacity(names.len()),
        bytes: HashMap::with_capacity(names.len()),
    };
    for name in names {
        let failed = |error| ScenePackError::Scene {
            scene: name.clone(),
            error,
        };
        let document = sources.read(&name).map_err(failed)?;
        let scene = RuntimeScene::build(&document, sources, registry).map_err(failed)?;
        let bytes = scene.scene.to_bytes().map_err(failed)?;
        built.bytes.insert(name.clone(), bytes);
        built.reports.push(BuiltSceneReport {
            name,
            warnings: scene.warnings,
            kept_as_text: scene.kept_as_text,
        });
    }
    if settings.warnings_are_errors {
        let with_warnings = |scene: &BuiltSceneReport| !scene.warnings.is_empty();
        let stopped: Vec<_> = built.reports.iter().filter(|s| with_warnings(s)).collect();
        if !stopped.is_empty() {
            let stopped = stopped.into_iter().cloned().collect();
            return Err(ScenePackError::Warnings(stopped));
        }
    }
    Ok(built)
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
/// Every scene is built before the first byte is written. The same scenes, sources and
/// registry give the same bytes.
///
/// # Errors
///
/// [`ScenePackError::Scene`] for the first scene that cannot be read or is not valid,
/// [`ScenePackError::Warnings`] when a scene has a warning and the settings say that a
/// warning is an error, and [`ScenePackError::Pack`] when the pack cannot be written.
pub fn build_scene_pack<N: AsRef<str>>(
    names: &[N],
    sources: &SceneSources,
    registry: &ComponentRegistry,
    settings: ScenePackSettings,
    pack: impl Write + Seek,
    index: impl Write,
) -> Result<ScenePackReport, ScenePackError> {
    let built = build(names, sources, registry, settings)?;
    let names: Vec<String> = built.names().into_iter().map(str::to_owned).collect();
    let (scenes, reader) = built.into_reader();
    let pack = build_asset_pack(&AssetRoot::new(""), &reader, &names, pack, index);
    let pack = pack.map_err(ScenePackError::Pack)?;
    Ok(ScenePackReport { scenes, pack })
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
    let built = build(names, sources, registry, settings)?;
    let names: Vec<String> = built.names().into_iter().map(str::to_owned).collect();
    let (scenes, reader) = built.into_reader();
    let pack = build_asset_pack_files(&AssetRoot::new(""), &reader, &names, pack, index);
    let pack = pack.map_err(ScenePackError::Pack)?;
    Ok(ScenePackReport { scenes, pack })
}
