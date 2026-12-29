//! The component that says which mesh an entity shows.

use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};

use super::{MeshSource, PrimitiveType};

/// Mesh component that references mesh data
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Mesh {
    /// Source of the mesh data
    pub source: MeshSource,
    /// Whether it is seen and whether it casts a shadow (REQ-RND-157). It does both unless a
    /// scene says otherwise. Of a model it holds for every part; a node of the model can say
    /// it for itself.
    pub shadow: MeshShadow,
}
vibe_core::component!(Mesh);

impl Serialize for Mesh {
    /// A text leaves out a shadow that is the usual one, so that a scene file that is saved
    /// again stays as it was. Bytes have every field, because they are read by their place.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let has_shadow = !serializer.is_human_readable() || self.shadow != MeshShadow::Casts;
        let mut fields = serializer.serialize_struct("Mesh", 1 + usize::from(has_shadow))?;
        fields.serialize_field("source", &self.source)?;
        if has_shadow {
            fields.serialize_field("shadow", &self.shadow)?;
        } else {
            fields.skip_field("shadow")?;
        }
        fields.end()
    }
}

/// Whether a mesh is seen and whether it casts a shadow, in the maps of the sun and of every
/// lamp and in the traced shadow of a lamp (REQ-RND-157).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MeshShadow {
    /// It is seen and casts a shadow.
    #[default]
    Casts,
    /// It is seen and casts no shadow: light falls on what is behind it as if it were not
    /// there.
    None,
    /// It casts a shadow and no view shows it: not the camera, a reflection, the mirror of
    /// water or bounced light.
    Only,
}

impl MeshShadow {
    /// Whether a view shows the mesh.
    #[must_use]
    pub fn is_seen(self) -> bool {
        self != Self::Only
    }

    /// Whether the mesh casts a shadow.
    #[must_use]
    pub fn casts(self) -> bool {
        self != Self::None
    }
}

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
            shadow: MeshShadow::Casts,
        }
    }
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
        self.shadow = MeshShadow::None;
        self
    }

    /// The same mesh, which casts its shadow and is seen in no view (REQ-RND-157): a simple
    /// shape that stands in the light for something that is too far away to have its outline.
    #[must_use]
    pub fn shadow_only(mut self) -> Self {
        self.shadow = MeshShadow::Only;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-157, criterion 1
    #[test]
    fn req_rnd_157_a_scene_says_what_a_mesh_does_about_shadows() {
        let written = serde_json::to_value(Mesh::cube()).expect("a mesh is data");
        assert!(written.get("shadow").is_none(), "{written}");
        let read: Mesh = serde_json::from_value(written).expect("a mesh");
        assert_eq!(read.shadow, MeshShadow::Casts);
        assert_eq!(Mesh::default().shadow, MeshShadow::Casts);
        assert_eq!(Mesh::asset("kit.glb").shadow, MeshShadow::Casts);

        let others = [
            (Mesh::cube().without_shadow(), "none", MeshShadow::None),
            (Mesh::cube().shadow_only(), "only", MeshShadow::Only),
        ];
        for (mesh, name, shadow) in others {
            let written = serde_json::to_value(mesh).expect("data");
            assert_eq!(written["shadow"], name);
            let read: Mesh = serde_json::from_value(written).expect("a mesh");
            assert_eq!(read.shadow, shadow);
        }
        let seen_and_casts = [MeshShadow::Casts, MeshShadow::None, MeshShadow::Only]
            .map(|shadow| (shadow.is_seen(), shadow.casts()));
        assert_eq!(seen_and_casts, [(true, true), (true, false), (false, true)]);
        // A scene cannot say anything else.
        let other = serde_json::json!({ "shadow": "sun" });
        assert!(serde_json::from_value::<Mesh>(other).is_err());
    }
}
