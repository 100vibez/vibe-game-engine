//! GLTF model loading functionality.
//!
//! Provides structures and loaders for parsing GLTF and GLB files,
//! extracting mesh data, materials, and embedded textures.

mod buffers;
mod inspection;
pub use inspection::InspectedModel;
mod materials;

use std::path::Path;
use thiserror::Error;

use crate::{AssetReader, PictureSettings};

pub use materials::{
    emissive_luminance, GltfAlphaMode, GltfMaterial, GltfTexture, BLENDER_EMISSIVE_LUMINANCE,
    GLTF_EMISSIVE_LUMINANCE,
};

/// Error type for GLTF loading operations.
#[derive(Debug, Error)]
pub enum GltfError {
    /// IO error while reading file.
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    /// GLTF parsing failed.
    #[error("Parse error: {0}")]
    ParseError(String),

    /// Required data is missing from the GLTF file.
    #[error("Missing data: {0}")]
    MissingData(String),

    /// Unsupported GLTF feature encountered.
    #[error("Unsupported feature: {0}")]
    UnsupportedFeature(String),
}

/// A single primitive within a GLTF mesh.
#[derive(Debug, Clone)]
pub struct GltfPrimitive {
    /// Vertex positions.
    pub positions: Vec<[f32; 3]>,

    /// Vertex normals (optional).
    pub normals: Option<Vec<[f32; 3]>>,

    /// Texture coordinates (UV mapping, optional).
    pub uvs: Option<Vec<[f32; 2]>>,

    /// Index buffer for indexed rendering (optional).
    pub indices: Option<Vec<u32>>,

    /// Index of the material to use for this primitive.
    pub material_index: Option<usize>,
}

/// A mesh loaded from a GLTF file.
#[derive(Debug, Clone)]
pub struct GltfMesh {
    /// Optional name of the mesh.
    pub name: Option<String>,

    /// Primitives that make up this mesh.
    pub primitives: Vec<GltfPrimitive>,
}

/// A mesh placed in the scene of a GLTF file.
#[derive(Debug, Clone, PartialEq)]
pub struct GltfNode {
    /// Index into [`GltfScene::meshes`].
    pub mesh_index: usize,

    /// Column-major transform relative to the file's origin.
    pub transform: [[f32; 4]; 4],
}

/// The complete scene loaded from a GLTF file.
#[derive(Debug, Clone)]
pub struct GltfScene {
    /// Placed meshes of the default scene, with parent transforms applied.
    pub nodes: Vec<GltfNode>,

    /// All meshes in the scene.
    pub meshes: Vec<GltfMesh>,

    /// All materials in the scene.
    pub materials: Vec<GltfMaterial>,

    /// All textures in the scene.
    pub textures: Vec<GltfTexture>,

    /// How textures are made from the pictures inside the file and read. The loader gives the
    /// defaults. The engine sets what the import settings of the file say.
    pub picture_settings: PictureSettings,

    /// The luminance in cd/m² of an emissive value of 1 in this file: the emissive colour
    /// times the strength of a material times this is the luminance of its glow. The loader
    /// gives the value of the program that wrote the file ([`emissive_luminance`]). The engine
    /// sets what the import settings of the file say (REQ-RND-059).
    pub emissive_luminance: f32,
}

/// GLTF file loader.
pub struct GltfLoader;

impl GltfLoader {
    /// Load a GLTF file from bytes.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The raw bytes of the GLTF or GLB file
    ///
    /// # Returns
    ///
    /// A `GltfScene` containing all loaded meshes, materials, and textures.
    pub fn load_from_bytes(bytes: &[u8]) -> Result<GltfScene, GltfError> {
        // Detect if this is GLB (binary) or GLTF (JSON)
        if bytes.len() >= 4 && &bytes[0..4] == b"glTF" {
            Self::load_glb_from_bytes(bytes)
        } else {
            Self::load_gltf_json_from_bytes(bytes)
        }
    }

    /// Load a GLTF file from a file path.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the GLTF or GLB file
    ///
    /// # Returns
    ///
    /// A `GltfScene` containing all loaded meshes, materials, and textures.
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<GltfScene, GltfError> {
        Self::load_with(&AssetReader::default(), path)
    }

    /// Loads a GLTF or GLB file, and reads it through `reader` (REQ-ASSET-004).
    ///
    /// Buffers in separate files are read through `reader`, too. Images in separate files
    /// are read later, by [`GltfTexture::encoded_with`].
    ///
    /// # Errors
    ///
    /// Returns an error if the file or one of its buffers cannot be read, or if it is not
    /// a valid GLTF file.
    pub fn load_with(reader: &AssetReader, path: impl AsRef<Path>) -> Result<GltfScene, GltfError> {
        let path = path.as_ref();
        let bytes = reader.read(path)?;
        let gltf =
            gltf::Gltf::from_slice(&bytes).map_err(|e| GltfError::ParseError(e.to_string()))?;
        let buffers = buffers::read(&gltf.document, gltf.blob, path.parent(), reader)?;
        Self::parse_gltf_document(gltf.document, buffers, path.parent())
    }

    /// Load a binary GLB file from bytes.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The raw bytes of the GLB file
    ///
    /// # Returns
    ///
    /// A `GltfScene` containing all loaded meshes, materials, and textures.
    pub fn load_glb_from_bytes(bytes: &[u8]) -> Result<GltfScene, GltfError> {
        // Use import_slice which correctly handles GLB format and extracts
        // the BIN chunk properly (passing full GLB bytes as blob is wrong)
        let (document, buffer_data, _images) =
            gltf::import_slice(bytes).map_err(|e| GltfError::ParseError(e.to_string()))?;

        Self::parse_gltf_document(document, buffer_data, None)
    }

    /// Load a JSON GLTF file from bytes (without external resources).
    fn load_gltf_json_from_bytes(bytes: &[u8]) -> Result<GltfScene, GltfError> {
        let gltf =
            gltf::Gltf::from_slice(bytes).map_err(|e| GltfError::ParseError(e.to_string()))?;

        // For JSON GLTF, we can't easily load external buffers without a base path
        // This will only work for GLTF files with embedded data URIs
        let buffer_data = vec![];

        Self::parse_gltf(gltf, buffer_data)
    }

    /// Parse a GLTF Document with buffer data into a `GltfScene`.
    ///
    /// This is used by `import_slice` which returns a `Document` directly.
    /// `folder` is where images in separate files are found.
    #[allow(clippy::needless_pass_by_value)]
    fn parse_gltf_document(
        document: gltf::Document,
        buffer_data: Vec<gltf::buffer::Data>,
        folder: Option<&Path>,
    ) -> Result<GltfScene, GltfError> {
        let mut meshes = Vec::new();
        let mut materials = Vec::new();
        let mut textures = Vec::new();

        // Load materials
        for material in document.materials() {
            materials.push(materials::parse_material(&material));
        }

        // Load textures
        for texture in document.textures() {
            textures.push(materials::parse_texture(&texture, &buffer_data, folder));
        }

        // Load meshes
        for mesh in document.meshes() {
            let mut primitives = Vec::new();

            for primitive in mesh.primitives() {
                let reader =
                    primitive.reader(|buffer| buffer_data.get(buffer.index()).map(|d| &d.0[..]));

                // Read positions (required)
                let positions = reader
                    .read_positions()
                    .ok_or_else(|| {
                        GltfError::MissingData("Mesh positions are required".to_string())
                    })?
                    .collect::<Vec<[f32; 3]>>();

                // Read normals (optional)
                let normals = reader
                    .read_normals()
                    .map(Iterator::collect::<Vec<[f32; 3]>>);

                // Read UVs (optional)
                let uvs = reader
                    .read_tex_coords(0)
                    .map(|uvs| uvs.into_f32().collect::<Vec<[f32; 2]>>());

                // Read indices (optional)
                let indices = reader
                    .read_indices()
                    .map(|i| i.into_u32().collect::<Vec<u32>>());

                // Get material index
                let material_index = primitive.material().index();

                primitives.push(GltfPrimitive {
                    positions,
                    normals,
                    uvs,
                    indices,
                    material_index,
                });
            }

            meshes.push(GltfMesh {
                name: mesh.name().map(String::from),
                primitives,
            });
        }

        let mut nodes = Vec::new();
        let scene = document
            .default_scene()
            .or_else(|| document.scenes().next());
        for node in scene.iter().flat_map(gltf::Scene::nodes) {
            Self::collect_nodes(&node, glam::Mat4::IDENTITY, &mut nodes);
        }

        Ok(GltfScene {
            nodes,
            meshes,
            materials,
            textures,
            picture_settings: PictureSettings::default(),
            emissive_luminance: emissive_luminance(document.as_json().asset.generator.as_deref()),
        })
    }

    /// Collects a node and its children, with transforms relative to the file.
    fn collect_nodes(node: &gltf::Node, parent: glam::Mat4, nodes: &mut Vec<GltfNode>) {
        let transform = parent * glam::Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            nodes.push(GltfNode {
                mesh_index: mesh.index(),
                transform: transform.to_cols_array_2d(),
            });
        }
        for child in node.children() {
            Self::collect_nodes(&child, transform, nodes);
        }
    }

    /// Parse a GLTF structure with buffer data into a `GltfScene`.
    ///
    /// This is used for JSON GLTF files parsed with `Gltf::from_slice`.
    #[allow(clippy::needless_pass_by_value)]
    fn parse_gltf(
        gltf: gltf::Gltf,
        buffer_data: Vec<gltf::buffer::Data>,
    ) -> Result<GltfScene, GltfError> {
        // Delegate to the document parser (Gltf wraps Document)
        Self::parse_gltf_document(gltf.document, buffer_data, None)
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests;
