//! Information used when inspecting a model or validating a cached preview.
use super::{buffers, AssetReader, GltfLoader};
use crate::model::{Model, ModelError};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

/// A model together with facts that the render meshes alone do not retain.
pub struct InspectedModel {
    /// The same placed meshes, materials and textures as an ordinary load.
    pub scene: Model,
    /// Triangles across placements, absent if any placed primitive is not a triangle list.
    pub triangles: Option<usize>,
    /// Cache discriminator for the source, external buffers and encoded pictures.
    pub revision: u64,
}

impl GltfLoader {
    /// Reads a model and its picture dependencies for an editor preview.
    ///
    /// # Errors
    ///
    /// Returns the parse or read error if a required file cannot be loaded.
    pub fn inspect_file(path: &Path) -> Result<InspectedModel, ModelError> {
        let reader = AssetReader::default();
        let bytes = reader.read(path)?;
        let gltf =
            gltf::Gltf::from_slice(&bytes).map_err(|e| ModelError::ParseError(e.to_string()))?;
        let data = buffers::read(&gltf.document, gltf.blob, path.parent(), &reader)?;
        let mut revision = DefaultHasher::new();
        bytes.hash(&mut revision);
        for buffer in &data {
            buffer.0.hash(&mut revision);
        }
        let counts: Vec<_> = gltf.document.meshes().map(count).collect();
        let scene = Self::parse_gltf_document(gltf.document, data, path.parent())?;
        for texture in &scene.textures {
            // Studio rendering tolerates unreadable images. Hash absence
            // separately so repair invalidates the untextured picture.
            texture.encoded().ok().hash(&mut revision);
        }
        let placed = scene.placed_meshes();
        let triangles = if placed.is_empty() {
            counts.into_iter().sum()
        } else {
            placed.iter().map(|n| counts[n.mesh_index]).sum()
        };
        Ok(InspectedModel {
            scene,
            triangles,
            revision: revision.finish(),
        })
    }
}

fn count(mesh: gltf::Mesh<'_>) -> Option<usize> {
    mesh.primitives()
        .map(|p| {
            if p.mode() != gltf::mesh::Mode::Triangles {
                return None;
            }
            let n = p
                .indices()
                .or_else(|| p.get(&gltf::Semantic::Positions))?
                .count();
            n.is_multiple_of(3).then_some(n / 3)
        })
        .sum()
}
