//! The nodes of a model: what they are called, what they hang on and where they are at rest
//! (REQ-ASSET-043).

use glam::Mat4;

use super::Model;

/// A node of a model: a place with a name, which may show a mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelNode {
    /// The name in the source file, if it has one. Two nodes may have the same.
    pub name: Option<String>,

    /// The node that this one hangs on, as an index into [`Model::nodes`]. It stands earlier in
    /// that list. `None` hangs on the model itself.
    pub parent: Option<usize>,

    /// The mesh that is shown here, as an index into [`Model::meshes`].
    pub mesh: Option<usize>,

    /// The place at rest relative to the parent, as a column-major matrix.
    pub transform: [[f32; 4]; 4],

    /// Whether the mesh of this node and of all that hangs on it casts a shadow
    /// (REQ-RND-157). A glTF file says no with `"extras": {"cast_shadows": false}` at the
    /// node.
    pub cast_shadows: bool,
}

impl ModelNode {
    /// A node without a name that hangs on the model itself and shows the mesh with the index
    /// `mesh`.
    #[must_use]
    pub fn of_mesh(mesh: usize, transform: [[f32; 4]; 4]) -> Self {
        Self {
            name: None,
            parent: None,
            mesh: Some(mesh),
            transform,
            cast_shadows: true,
        }
    }
}

/// A mesh with its place in the model at rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedMesh {
    /// Index into [`Model::meshes`].
    pub mesh_index: usize,

    /// Column-major transform relative to the origin of the model.
    pub transform: [[f32; 4]; 4],

    /// Whether it casts a shadow: its node and every node that this one hangs on say so.
    pub cast_shadows: bool,
}

impl Model {
    /// The place of each node at rest, relative to the origin of the model, in the order of
    /// [`Model::nodes`].
    #[must_use]
    pub fn places_at_rest(&self) -> Vec<Mat4> {
        let mut places: Vec<Mat4> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let parent = node.parent.and_then(|parent| places.get(parent));
            let parent = parent.copied().unwrap_or(Mat4::IDENTITY);
            places.push(parent * Mat4::from_cols_array_2d(&node.transform));
        }
        places
    }

    /// Whether each node casts a shadow, in the order of [`Model::nodes`]: it and every node
    /// that it hangs on say so.
    #[must_use]
    pub fn casters(&self) -> Vec<bool> {
        let mut casters: Vec<bool> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let parent = node.parent.and_then(|parent| casters.get(parent));
            casters.push(node.cast_shadows && parent.copied().unwrap_or(true));
        }
        casters
    }

    /// The meshes that the nodes show, each with its place at rest, in the order of the nodes.
    /// Of a model with levels of detail they are those of the finest that has any
    /// ([`Self::meshes_in_levels`] has all).
    #[must_use]
    pub fn placed_meshes(&self) -> Vec<PlacedMesh> {
        let meshes = self.meshes_in_levels();
        let finest = meshes.iter().map(|(_, levels)| levels.start).min();
        meshes
            .into_iter()
            .filter(|(_, levels)| Some(levels.start) == finest)
            .map(|(mesh, _)| mesh)
            .collect()
    }

    /// The first node with the name `name`, as an index into [`Model::nodes`].
    #[must_use]
    pub fn node(&self, name: &str) -> Option<usize> {
        self.nodes
            .iter()
            .position(|node| node.name.as_deref() == Some(name))
    }
}
