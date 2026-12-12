//! The pack that a game loads its scenes from (REQ-SCENE-031).

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vibe_core::ecs::World;
use vibe_scene::{ComponentRegistry, RuntimeScene, SceneError, SceneHandle, SceneSpawner};

use crate::scene_pack::{PackedSceneError, ScenePack};
use crate::scene_settings::insert_runtime_scene_settings;

/// Where the pack of scenes of a game is.
pub(crate) enum ScenePackSource {
    /// The pack file and its index file.
    Files(PathBuf, PathBuf),
    /// The bytes of the pack and of its index.
    Bytes(Vec<u8>, Vec<u8>),
}

/// The pack of scenes of a game: open, or the reason why it is not.
pub(crate) struct PackedScenes {
    /// How an error names the pack: its file, or `in memory`.
    label: String,
    opened: Result<ScenePack, Arc<PackedSceneError>>,
}

impl PackedScenes {
    /// Opens the pack for a game with the component types of `registry`.
    ///
    /// A pack that cannot be opened, or that was built for other types (REQ-SCENE-029), is
    /// written to the log once. Every scene then fails with that reason.
    pub(crate) fn open(from: ScenePackSource, registry: &ComponentRegistry) -> Self {
        let (opened, label) = match from {
            ScenePackSource::Files(pack, index) => {
                let label = pack.display().to_string();
                (ScenePack::open_files(&pack, &index, registry), label)
            }
            ScenePackSource::Bytes(pack, index) => {
                let label = "in memory".to_owned();
                (ScenePack::open_bytes(pack, &index, registry), label)
            }
        };
        if let Err(error) = &opened {
            log::error!("No scene of the pack of scenes ({label}) can be loaded: {error}");
        }
        Self {
            label,
            opened: opened.map_err(Arc::new),
        }
    }

    /// Reads the runtime scene that the pack has under the path that the game names the
    /// scene by. No file is read.
    pub(crate) fn scene(&self, path: &Path) -> Result<RuntimeScene, SceneError> {
        let name = path.to_string_lossy();
        log::info!(
            "Loading scene '{name}' from the pack of scenes ({})",
            self.label
        );
        let read = match &self.opened {
            Ok(pack) => pack.scene(&name).map_err(|error| Arc::new(error) as _),
            Err(error) => Err(Arc::clone(error) as Arc<dyn Error + Send + Sync>),
        };
        read.map_err(|error| SceneError::FromPack {
            scene: name.into_owned(),
            pack: self.label.clone(),
            error,
        })
    }
}

/// Spawns the entities of a runtime scene and inserts its settings as resources, as a text
/// scene is spawned. What could not be used is written to the log.
pub(crate) fn spawn_runtime_scene(
    world: &mut World,
    scene: &RuntimeScene,
) -> Result<SceneHandle, SceneError> {
    let (handle, mut warnings) = SceneSpawner::spawn_runtime_reporting(world, scene)?;
    log::info!(
        "Spawned {} entities from the runtime scene '{}'",
        SceneSpawner::entities(world, handle).map_or(0, |entities| entities.len()),
        scene.name
    );
    warnings.extend(insert_runtime_scene_settings(world, scene));
    for warning in &warnings {
        log::warn!("Scene '{}': {warning}", scene.name);
    }
    Ok(handle)
}
