//! The reader of glTF and GLB files: the one code that names the format (REQ-ASSET-017).
//!
//! It reads a file into a [`Model`], with mesh data, materials and the pictures inside the
//! file. It runs in the build step, in the editor and in a game without a pack.

mod buffers;
mod clear_coat;
mod clips;
mod ground;
mod inspection;
pub use inspection::InspectedModel;
mod left_out;
mod light_through;
mod materials;
mod nodes;

use std::path::Path;

use crate::model::{MeshInModel, MeshPart, Model, ModelError};
use crate::{AssetReader, PictureSettings};

pub use materials::{emissive_luminance, BLENDER_EMISSIVE_LUMINANCE, GLTF_EMISSIVE_LUMINANCE};

#[cfg(test)]
thread_local! {
    /// How often the reader read a file on this thread, for the tests that a game with a pack
    /// does not call it (REQ-ASSET-018, criterion 2).
    pub(crate) static CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Takes the bytes of a file apart and checks them.
///
/// The library refuses a file that requires an extension that it does not know. The clear coat
/// and the light through thin surfaces are of these, and this reader reads them itself
/// (REQ-RND-152, REQ-RND-154).
fn open(bytes: &[u8]) -> Result<gltf::Gltf, ModelError> {
    let read = gltf::Gltf::from_slice_without_validation(bytes).map_err(parse_error)?;
    let mut json = read.document.into_json();
    json.extensions_required
        .retain(|name| name != clear_coat::NAME && name != light_through::EXTENSION);
    Ok(gltf::Gltf {
        document: gltf::Document::from_json(json).map_err(parse_error)?,
        blob: read.blob,
    })
}

#[allow(clippy::needless_pass_by_value)]
fn parse_error(error: gltf::Error) -> ModelError {
    ModelError::ParseError(error.to_string())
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
    /// A `Model` containing all loaded meshes, materials, and textures.
    pub fn load_from_bytes(bytes: &[u8]) -> Result<Model, ModelError> {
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
    /// A `Model` containing all loaded meshes, materials, and textures.
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Model, ModelError> {
        Self::load_with(&AssetReader::default(), path)
    }

    /// Loads a GLTF or GLB file, and reads it through `reader` (REQ-ASSET-004).
    ///
    /// Buffers in separate files are read through `reader`, too. Images in separate files
    /// are read later, by [`ModelTexture::encoded_with`](crate::ModelTexture::encoded_with).
    ///
    /// # Errors
    ///
    /// Returns an error if the file or one of its buffers cannot be read, or if it is not
    /// a valid GLTF file.
    pub fn load_with(reader: &AssetReader, path: impl AsRef<Path>) -> Result<Model, ModelError> {
        let path = path.as_ref();
        Self::load_bytes_with(reader, path, &reader.read(path)?)
    }

    /// Loads the GLTF or GLB file `path` whose bytes are `bytes`, as [`Self::load_with`] does.
    ///
    /// # Errors
    ///
    /// Those of [`Self::load_with`].
    pub fn load_bytes_with(
        reader: &AssetReader,
        path: &Path,
        bytes: &[u8],
    ) -> Result<Model, ModelError> {
        Self::read_for_pack(reader, path, bytes).map(|(model, _)| model)
    }

    /// Loads the file `path`, whose bytes are `bytes`, for the build step, and names what the
    /// file has that a [`Model`] does not carry (REQ-ASSET-018, criterion 8).
    pub(crate) fn read_for_pack(
        reader: &AssetReader,
        path: &Path,
        bytes: &[u8],
    ) -> Result<(Model, Vec<String>), ModelError> {
        let gltf = open(bytes)?;
        let left_out = left_out::of(&gltf.document);
        let buffers = buffers::read(&gltf.document, gltf.blob, path.parent(), reader)?;
        let model = Self::parse_gltf_document(gltf.document, buffers, path.parent())?;
        Ok((model, left_out))
    }

    /// Load a binary GLB file from bytes.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The raw bytes of the GLB file
    ///
    /// # Returns
    ///
    /// A `Model` containing all loaded meshes, materials, and textures.
    pub fn load_glb_from_bytes(bytes: &[u8]) -> Result<Model, ModelError> {
        let gltf::Gltf { document, blob } = open(bytes)?;
        let buffer_data = gltf::import_buffers(&document, None, blob).map_err(parse_error)?;
        // A file with a picture that cannot be read is refused here.
        gltf::import_images(&document, None, &buffer_data).map_err(parse_error)?;

        Self::parse_gltf_document(document, buffer_data, None)
    }

    /// Load a JSON GLTF file from bytes (without external resources).
    fn load_gltf_json_from_bytes(bytes: &[u8]) -> Result<Model, ModelError> {
        let gltf = open(bytes)?;

        // For JSON GLTF, we can't easily load external buffers without a base path
        // This will only work for GLTF files with embedded data URIs
        let buffer_data = vec![];

        Self::parse_gltf(gltf, buffer_data)
    }

    /// Parse a GLTF Document with buffer data into a `Model`. Every reading of a file comes here.
    ///
    /// This is used by `import_slice` which returns a `Document` directly.
    /// `folder` is where images in separate files are found.
    #[allow(clippy::needless_pass_by_value)]
    fn parse_gltf_document(
        document: gltf::Document,
        buffer_data: Vec<gltf::buffer::Data>,
        folder: Option<&Path>,
    ) -> Result<Model, ModelError> {
        #[cfg(test)]
        CALLS.with(|calls| calls.set(calls.get() + 1));
        let mut meshes = Vec::new();
        let mut materials = Vec::new();
        let mut textures = Vec::new();

        // Load materials
        for (in_file, file) in document.materials().zip(&document.as_json().materials) {
            let mut material = materials::parse_material(&in_file, file);
            // The library checks the references that it knows, and not this one.
            let known = |texture: &usize| *texture < document.textures().len();
            material.clearcoat_texture_index = material.clearcoat_texture_index.filter(known);
            light_through::keep_known_textures(&mut material, known);
            material.layers = ground::of(&in_file, document.textures().len());
            materials.push(material);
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
                        ModelError::MissingData("Mesh positions are required".to_string())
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

                // Get material index
                let material_index = primitive.material().index();

                // The second set, if a texture of the part lies on it (REQ-ASSET-044)
                let material = material_index.and_then(|index| materials.get(index));
                let second_uvs = material
                    .filter(|material: &&crate::ModelMaterial| {
                        material.layers.is_some() || material.reads_second_set()
                    })
                    .and_then(|_| reader.read_tex_coords(1))
                    .map(|uvs| uvs.into_f32().collect::<Vec<[f32; 2]>>());

                // Read indices (optional)
                let indices = reader
                    .read_indices()
                    .map(|i| i.into_u32().collect::<Vec<u32>>());

                primitives.push(MeshPart {
                    positions,
                    normals,
                    uvs,
                    second_uvs,
                    indices,
                    material_index,
                });
            }

            meshes.push(MeshInModel {
                name: mesh.name().map(String::from),
                parts: primitives,
            });
        }

        let nodes = nodes::of(&document);
        let clips = clips::of(&document, &buffer_data, &nodes)?;

        Ok(Model {
            nodes: nodes.list,
            clips,
            meshes,
            materials,
            textures,
            picture_settings: PictureSettings::default(),
            level_sizes: Vec::new(),
            emissive_luminance: emissive_luminance(document.as_json().asset.generator.as_deref()),
        })
    }

    /// Parse a GLTF structure with buffer data into a `Model`.
    ///
    /// This is used for JSON GLTF files parsed with `Gltf::from_slice`.
    #[allow(clippy::needless_pass_by_value)]
    fn parse_gltf(
        gltf: gltf::Gltf,
        buffer_data: Vec<gltf::buffer::Data>,
    ) -> Result<Model, ModelError> {
        // Delegate to the document parser (Gltf wraps Document)
        Self::parse_gltf_document(gltf.document, buffer_data, None)
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests;
