//! Reading runtime scenes from a pack, after its stamp is checked (REQ-SCENE-029), and
//! worlds in parts (REQ-SCENE-036).

use std::fmt;
use std::io;
use std::path::Path;

use vibe_assets::{AssetPath, AssetReader, AssetRoot, PackError};
use vibe_scene::{Cell, ComponentRegistry, RuntimeScene, SceneError, SceneStamp, WorldHeader};

use super::worlds::{always_loaded_name, cell_name};
use super::SCENE_STAMP_NAME;

/// A pack of runtime scenes that fits the component types of the program.
///
/// A pack is opened with the registry of the program. The stamp of the pack is read and
/// checked against the registry first, so a pack that was built with other types is
/// refused whole, before a scene is read from it.
pub struct ScenePack {
    reader: AssetReader,
    stamp: SceneStamp,
}

/// A built world as [`ScenePack::world`] reads it: what a game has of a world before it
/// loads a cell.
#[derive(Clone, Debug, PartialEq)]
pub struct PackedWorld {
    /// The name of the text scene, in its one spelling.
    pub name: String,
    /// Where the content of the world is: the grid, the names of the layers, and each
    /// cell with content.
    pub header: WorldHeader,
    /// The entities that are always loaded.
    pub always_loaded: RuntimeScene,
}

/// Why a pack of scenes was not opened, or a scene was not read from it.
#[derive(Debug)]
pub enum PackedSceneError {
    /// The pack or its index cannot be opened or is not valid, or the two are not of the
    /// same build.
    Pack(PackError),
    /// The pack does not have the name, or what it has under the name is cut short or
    /// changed.
    Read {
        /// The name of the scene, or the name of the stamp.
        name: String,
        /// What went wrong. Its kind is `NotFound` for a name that the pack does not have,
        /// and `InvalidData` for bytes that do not have the hash of the pack.
        error: io::Error,
    },
    /// The pack was built with other component types, or another form or encoding, than
    /// the program has. It is [`SceneError::Stamp`], which names the first thing that
    /// differs.
    Refused(SceneError),
    /// The bytes under the name are not a runtime scene that the program reads.
    Scene {
        /// The name of the scene.
        name: String,
        /// What is wrong with it.
        error: SceneError,
    },
}

impl fmt::Display for PackedSceneError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pack(error) => write!(out, "The pack of scenes cannot be opened: {error}"),
            Self::Read { name, error } => {
                write!(
                    out,
                    "'{name}' cannot be read from the pack of scenes: {error}"
                )
            }
            Self::Refused(error) => write!(out, "The pack of scenes is refused: {error}"),
            Self::Scene { name, error } => {
                write!(
                    out,
                    "The scene '{name}' of the pack cannot be used: {error}"
                )
            }
        }
    }
}

impl std::error::Error for PackedSceneError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Pack(error) => Some(error),
            Self::Read { error, .. } => Some(error),
            Self::Refused(error) | Self::Scene { error, .. } => Some(error),
        }
    }
}

impl ScenePack {
    /// Opens the pack file `pack` with the index file `index`, as
    /// [`build_scene_pack_files`](crate::build_scene_pack_files) writes them, for a program
    /// with the component types of `registry`.
    ///
    /// # Errors
    ///
    /// [`PackedSceneError::Pack`] when a file cannot be opened or is not valid,
    /// [`PackedSceneError::Read`] when the pack has no stamp or the stamp is damaged, and
    /// [`PackedSceneError::Refused`] when the registry gives another stamp.
    pub fn open_files(
        pack: &Path,
        index: &Path,
        registry: &ComponentRegistry,
    ) -> Result<Self, PackedSceneError> {
        let reader = AssetReader::of_pack_files(pack, index, &AssetRoot::new(""));
        Self::open(reader.map_err(PackedSceneError::Pack)?, registry)
    }

    /// Opens a pack and its index that are in memory, as [`ScenePack::open_files`] opens
    /// them from files.
    ///
    /// # Errors
    ///
    /// Those of [`ScenePack::open_files`].
    pub fn open_bytes(
        pack: Vec<u8>,
        index: &[u8],
        registry: &ComponentRegistry,
    ) -> Result<Self, PackedSceneError> {
        let reader = AssetReader::of_pack_bytes(pack, index, &AssetRoot::new(""));
        Self::open(reader.map_err(PackedSceneError::Pack)?, registry)
    }

    /// Opens a pack through a reader that gives each entry of the pack by its name, as the
    /// reader of a pack file does with an asset root that is empty. The stamp is read and
    /// checked against the registry, and nothing else is read.
    ///
    /// # Errors
    ///
    /// [`PackedSceneError::Read`] when the pack has no stamp or the stamp is damaged, and
    /// [`PackedSceneError::Refused`] when the registry gives another stamp.
    pub fn open(
        reader: AssetReader,
        registry: &ComponentRegistry,
    ) -> Result<Self, PackedSceneError> {
        let bytes = reader.read(SCENE_STAMP_NAME);
        let bytes = bytes.map_err(|error| PackedSceneError::Read {
            name: SCENE_STAMP_NAME.to_owned(),
            error,
        })?;
        let text = String::from_utf8_lossy(&bytes);
        let stamp = SceneStamp::from_json(&text).map_err(PackedSceneError::Refused)?;
        stamp.check(registry).map_err(PackedSceneError::Refused)?;
        Ok(Self { reader, stamp })
    }

    /// The stamp of the pack: what its scenes were built with.
    #[must_use]
    pub fn stamp(&self) -> &SceneStamp {
        &self.stamp
    }

    /// Reads the runtime scene that the pack has under a name. The name is brought to the
    /// one spelling of an asset name, as the build step does.
    ///
    /// # Errors
    ///
    /// [`PackedSceneError::Read`] when the pack does not have the name, or the bytes do
    /// not have the hash that the pack has for them, and [`PackedSceneError::Scene`] when
    /// the bytes are not a runtime scene.
    pub fn scene(&self, name: &str) -> Result<RuntimeScene, PackedSceneError> {
        self.runtime_scene(AssetPath::new(name).as_str().to_owned())
    }

    /// Opens the world that the pack has under the name of its text scene. The header and
    /// the part that is always loaded are read. No cell is read.
    ///
    /// # Errors
    ///
    /// [`PackedSceneError::Read`] when the pack does not have the name, or bytes do not
    /// have the hash that the pack has for them, and [`PackedSceneError::Scene`] when the
    /// name is of a scene that was not built as a world, when the header has another
    /// version than this engine reads, or when a part is damaged.
    pub fn world(&self, name: &str) -> Result<PackedWorld, PackedSceneError> {
        let name = AssetPath::new(name).as_str().to_owned();
        let header = WorldHeader::from_bytes(&self.bytes(&name)?);
        let header = header.map_err(|error| PackedSceneError::Scene {
            name: name.clone(),
            error,
        })?;
        let always_loaded = self.runtime_scene(always_loaded_name(&name))?;
        Ok(PackedWorld {
            name,
            header,
            always_loaded,
        })
    }

    /// Reads one cell of a world: the entities of its units of no layer. An entity
    /// without a parent in the cell has its parent in the part of the world that is
    /// always loaded.
    ///
    /// # Errors
    ///
    /// [`PackedSceneError::Read`] when the world has no content in the cell, which is so
    /// for every cell that its header does not have, or when the bytes do not have the
    /// hash that the pack has for them, and [`PackedSceneError::Scene`] when the bytes
    /// are not a runtime scene.
    pub fn cell(&self, world: &str, cell: Cell) -> Result<RuntimeScene, PackedSceneError> {
        self.runtime_scene(cell_name(AssetPath::new(world).as_str(), None, cell))
    }

    /// Reads what one layer of a world has in a cell: the entities of its units there
    /// (REQ-SCENE-035). `layer` is the place of the layer among the layers of the header
    /// of the world ([`WorldHeader::place_of_layer`]), as a cell of the header has it.
    ///
    /// # Errors
    ///
    /// As [`ScenePack::cell`]: the layer has no content in a cell that the header does
    /// not have for it.
    pub fn layer_cell(
        &self,
        world: &str,
        layer: u32,
        cell: Cell,
    ) -> Result<RuntimeScene, PackedSceneError> {
        self.runtime_scene(cell_name(AssetPath::new(world).as_str(), Some(layer), cell))
    }

    /// The bytes that the pack has under a name in its one spelling.
    fn bytes(&self, name: &str) -> Result<Vec<u8>, PackedSceneError> {
        self.reader
            .read(name)
            .map_err(|error| PackedSceneError::Read {
                name: name.to_owned(),
                error,
            })
    }

    /// Reads the runtime scene that the pack has under a name in its one spelling.
    fn runtime_scene(&self, name: String) -> Result<RuntimeScene, PackedSceneError> {
        let bytes = self.bytes(&name)?;
        RuntimeScene::from_bytes(&bytes).map_err(|error| PackedSceneError::Scene { name, error })
    }
}

impl fmt::Debug for ScenePack {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stamp = &self.stamp;
        out.debug_struct("ScenePack").field("stamp", stamp).finish()
    }
}
