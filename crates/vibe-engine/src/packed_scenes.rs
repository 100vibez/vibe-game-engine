//! The pack that a game loads its scenes from (REQ-SCENE-031).

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vibe_assets::AssetReader;
use vibe_core::ecs::World;
use vibe_scene::{Cell, ComponentRegistry, RuntimeScene, SceneError, SceneHandle, SceneSpawner};

use crate::scene_pack::{PackedSceneError, PackedWorld, ScenePack};
use crate::scene_settings::{carriers_of_settings, insert_settings_of, open_worlds, SettingsOf};

/// Where the pack of scenes of a game is.
pub(crate) enum ScenePackSource {
    /// The pack file and its index file.
    Files(PathBuf, PathBuf),
    /// The bytes of the pack and of its index.
    Bytes(Vec<u8>, Vec<u8>),
    /// A reader that gives each entry of the pack by its name.
    Reader(AssetReader),
}

/// The pack of scenes of a game: open, or the reason why it is not.
pub(crate) struct PackedScenes {
    /// How an error names the pack: its file, `in memory`, or `a reader`.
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
            ScenePackSource::Reader(reader) => {
                let label = "a reader".to_owned();
                (ScenePack::open(reader, registry), label)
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
        self.read(&name, |pack| pack.scene(&name))
    }

    /// Opens the world that the pack has under the path that the game names its text scene
    /// by: the header and the always loaded part. No cell is read.
    pub(crate) fn world(&self, path: &Path) -> Result<PackedWorld, SceneError> {
        let name = path.to_string_lossy();
        log::info!(
            "Opening world '{name}' from the pack of scenes ({})",
            self.label
        );
        self.read(&name, |pack| pack.world(&name))
    }

    /// Reads what a cell of a world of the pack has of no layer, or of the layer at a
    /// place among the layers of the header of the world.
    pub(crate) fn cell(
        &self,
        world: &str,
        layer: Option<u32>,
        cell: Cell,
    ) -> Result<RuntimeScene, SceneError> {
        self.read(world, |pack| match layer {
            Some(layer) => pack.layer_cell(world, layer, cell),
            None => pack.cell(world, cell),
        })
    }

    /// Reads from the pack, for the scene or the world `name`.
    fn read<T>(
        &self,
        name: &str,
        read: impl FnOnce(&ScenePack) -> Result<T, PackedSceneError>,
    ) -> Result<T, SceneError> {
        let read = match &self.opened {
            Ok(pack) => read(pack).map_err(|error| Arc::new(error) as _),
            Err(error) => Err(Arc::clone(error) as Arc<dyn Error + Send + Sync>),
        };
        read.map_err(|error| SceneError::FromPack {
            scene: name.to_owned(),
            pack: self.label.clone(),
            error,
        })
    }
}

/// Spawns a runtime scene validated by [`SceneSpawner::check_runtime`] in
/// `Scenes::read` before it replaces any other scene. Installs its settings
/// as for a text scene and logs unused data.
pub(crate) fn spawn_runtime_scene(
    world: &mut World,
    scene: RuntimeScene,
) -> Result<SceneHandle, SceneError> {
    let settings = carriers_of_settings(&scene);
    let name = scene.name.clone();
    let count = scene.entities.len();
    let mut units = scene.into_units()?;
    if units.is_empty() {
        units.push(Vec::new());
    }
    let mut handle = None;
    for unit in units {
        let put = SceneSpawner::spawn_runtime_unit_reporting(world, handle, &unit);
        let (spawn, warnings) = put.inspect_err(|_| {
            if let Some(known) = handle {
                let _ = SceneSpawner::despawn(world, known);
            }
        })?;
        handle = Some(spawn);
        for warning in warnings {
            log::warn!("Scene '{name}': {warning}");
        }
    }
    log::info!("Spawned {count} entities from the runtime scene '{name}'");
    let handle = handle.ok_or_else(|| SceneError::RuntimeScene("missing spawn".to_owned()))?;
    let open = open_worlds(world);
    for warning in insert_settings_of(world, &settings, SettingsOf::Scene(handle), &open) {
        log::warn!("Scene '{name}': {warning}");
    }
    Ok(handle)
}
