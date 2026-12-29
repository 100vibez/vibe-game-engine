//! The component that says which mesh an entity shows.

use serde::{Deserialize, Serialize};

use super::{MeshSource, PrimitiveType};

/// Mesh component that references mesh data
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mesh {
    /// Source of the mesh data
    pub source: MeshSource,
    /// Whether it casts a shadow, in the maps of the sun and of every lamp (REQ-RND-157).
    /// `true` unless a scene says otherwise. Of a model it holds for every part; a node of
    /// the model can say no for itself.
    #[serde(skip_serializing_if = "is_true")]
    pub cast_shadows: bool,
}
vibe_core::component!(Mesh);

impl Default for Mesh {
    fn default() -> Self {
        Self::from(MeshSource::default())
    }
}

impl From<MeshSource> for Mesh {
    /// A mesh that casts a shadow.
    fn from(source: MeshSource) -> Self {
        Self {
            source,
            cast_shadows: true,
        }
    }
}

// The signature is that of `skip_serializing_if`.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_true(value: &bool) -> bool {
    *value
}

impl Mesh {
    /// Create a mesh from a primitive type
    #[must_use]
    pub fn primitive(primitive: PrimitiveType) -> Self {
        Self::from(MeshSource::Primitive(primitive))
    }

    /// Create a mesh from an asset path
    pub fn asset(path: impl Into<String>) -> Self {
        Self::from(MeshSource::Asset(path.into()))
    }

    /// Create a cube mesh
    #[must_use]
    pub fn cube() -> Self {
        Self::primitive(PrimitiveType::Cube)
    }

    /// Create a plane mesh
    #[must_use]
    pub fn plane() -> Self {
        Self::primitive(PrimitiveType::Plane)
    }

    /// The same mesh, which casts no shadow (REQ-RND-157): the sun and the lamps light what
    /// is behind it as if it were not there.
    #[must_use]
    pub fn without_shadow(mut self) -> Self {
        self.cast_shadows = false;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-157, criterion 1
    #[test]
    fn req_rnd_157_a_mesh_casts_a_shadow_unless_the_scene_says_no() {
        let written = serde_json::to_value(Mesh::cube()).expect("a mesh is data");
        assert!(written.get("cast_shadows").is_none(), "{written}");
        let read: Mesh = serde_json::from_value(written).expect("a mesh");
        assert!(read.cast_shadows);
        assert!(Mesh::default().cast_shadows && Mesh::asset("kit.glb").cast_shadows);

        let written = serde_json::to_value(Mesh::cube().without_shadow()).expect("data");
        assert_eq!(written["cast_shadows"], false);
        let read: Mesh = serde_json::from_value(written).expect("a mesh");
        assert!(!read.cast_shadows);
    }
}
