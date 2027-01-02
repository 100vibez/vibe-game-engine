//! A model in memory, in a type of the engine that no file format names (REQ-ASSET-017).
//!
//! The reader of a source format gives a [`Model`]. The build step writes it into a pack in the
//! form of the engine, and a game that is given a pack reads that form (REQ-ASSET-018).

mod clips;
mod form;
mod ground;
mod levels;
mod material;
mod nodes;
mod placement;

use std::path::Path;

use thiserror::Error;

use crate::{AssetReader, GltfLoader, PictureSettings};

pub use clips::{ClipTrack, ModelClip, POSES_PER_SECOND};
pub use form::MODEL_FORM_VERSION;
pub(crate) use form::{decode, encode};
pub use ground::{GroundLayer, GroundLayers, LAYERS_OF_A_SET, MIXED_LAYERS};
pub use levels::are_level_sizes;
pub use material::{AlphaMode, ModelMaterial, ModelTexture};
pub use nodes::{ModelNode, NodeShadow, PlacedMesh};
pub use placement::{CoordinateStreams, TexturePlacement, TextureSlot};

/// Why a model was not read.
#[derive(Debug, Error)]
pub enum ModelError {
    /// IO error while reading file.
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    /// The source file is not valid.
    #[error("Parse error: {0}")]
    ParseError(String),

    /// Required data is missing from the source file.
    #[error("Missing data: {0}")]
    MissingData(String),

    /// The source file uses something that is not supported.
    #[error("Unsupported feature: {0}")]
    UnsupportedFeature(String),

    /// The model in a pack is in a form of another version of the build step.
    #[error(
        "The model in the pack has the form of version {found}, and this game reads version \
         {expected}: build the pack again"
    )]
    OtherForm {
        /// The version of the form in the pack.
        found: u32,
        /// The version that this game reads ([`MODEL_FORM_VERSION`]).
        expected: u32,
    },

    /// The model in a pack is not in the form of the engine, or is cut short.
    #[error("The model in the pack is not in the form of the engine ({0}): build the pack again")]
    NotTheForm(String),
}

/// One part of a mesh: vertices with one material.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshPart {
    /// Vertex positions.
    pub positions: Vec<[f32; 3]>,

    /// Vertex normals (optional).
    pub normals: Option<Vec<[f32; 3]>>,

    /// Texture coordinates (UV mapping, optional).
    pub uvs: Option<Vec<[f32; 2]>>,

    /// The second set of texture coordinates (optional), for the textures whose
    /// [`TexturePlacement`] names it (REQ-ASSET-044). The reader of glTF keeps it only for a
    /// part with such a texture.
    pub second_uvs: Option<Vec<[f32; 2]>>,

    /// Index buffer for indexed rendering (optional).
    pub indices: Option<Vec<u32>>,

    /// Index of the material to use for this primitive.
    pub material_index: Option<usize>,
}

/// A mesh of a model.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshInModel {
    /// Optional name of the mesh.
    pub name: Option<String>,

    /// The parts of the mesh, each with one material.
    pub parts: Vec<MeshPart>,
}

/// A model in memory: what the engine uses of a model file (REQ-ASSET-017).
///
/// The reader of a source format gives it, and so does the form of the engine in a pack
/// (REQ-ASSET-018).
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// The nodes of the model, each after the one that it hangs on. A node without a mesh is
    /// among them. [`Model::placed_meshes`] gives the meshes with their places in the model.
    pub nodes: Vec<ModelNode>,

    /// The movements of the nodes.
    pub clips: Vec<ModelClip>,

    /// All meshes of the model.
    pub meshes: Vec<MeshInModel>,

    /// All materials of the model.
    pub materials: Vec<ModelMaterial>,

    /// All textures of the model.
    pub textures: Vec<ModelTexture>,

    /// How textures are made from the pictures of the model and read. A reader gives the
    /// defaults. The engine sets what the import settings of the file say. The form in a pack
    /// does not carry it.
    pub picture_settings: PictureSettings,

    /// The luminance in cd/m² of an emissive value of 1 in this file: the emissive colour
    /// times the strength of a material times this is the luminance of its glow. The loader
    /// gives the value of the program that wrote the file
    /// ([`emissive_luminance`](crate::gltf_loader::emissive_luminance)). The engine
    /// sets what the import settings of the file say (REQ-RND-059).
    pub emissive_luminance: f32,

    /// The size on the screen at which each level of detail gives way to the next, as a part of
    /// the height of the picture: see [`Model::changes_of_level`]. A reader gives none. The
    /// engine sets what the import settings of the file say (REQ-RND-155).
    pub level_sizes: Vec<f32>,
}

impl Default for Model {
    /// A model without anything in it, whose materials would send out the light that they say.
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            clips: Vec::new(),
            meshes: Vec::new(),
            materials: Vec::new(),
            textures: Vec::new(),
            picture_settings: PictureSettings::default(),
            emissive_luminance: 1.0,
            level_sizes: Vec::new(),
        }
    }
}

/// Reads the model of the file `file` through `reader`.
///
/// A reader of a pack ([`AssetReader::reads_a_pack`]) gives the model in the form of the engine,
/// which the build step wrote (REQ-ASSET-018), and the reader of the source format is not called.
/// Any other reader gives the source file, which the reader of its format reads.
///
/// # Errors
///
/// When the file cannot be read, when the source file is not valid, and when the model in a pack
/// is not in the form of this version of the engine.
pub fn read_model(reader: &AssetReader, file: impl AsRef<Path>) -> Result<Model, ModelError> {
    let file = file.as_ref();
    let bytes = reader.read(file)?;
    if reader.reads_a_pack() {
        return decode(&bytes, file.parent());
    }
    GltfLoader::load_bytes_with(reader, file, &bytes)
}

/// The model of the source file `file`, whose bytes are `bytes`, in the form of the engine, and
/// what the source file has that the form does not carry, for the build step (REQ-ASSET-018).
pub(crate) fn pack_form(
    reader: &AssetReader,
    file: &Path,
    bytes: &[u8],
) -> Result<(Vec<u8>, Vec<String>), ModelError> {
    let (model, left_out) = GltfLoader::read_for_pack(reader, file, bytes)?;
    Ok((encode(&model, file.parent()), left_out))
}

#[cfg(test)]
mod tests;
