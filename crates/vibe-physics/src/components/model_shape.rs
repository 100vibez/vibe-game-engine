//! A collider shape made from a mesh of a model (REQ-PHYS-025 to REQ-PHYS-028).
//!
//! Physics does not read model files. The shape names the model and the mesh, and the
//! engine loads the model, cooks the shape on a thread with [`CookedShape`] and gives it to
//! the component. Until then the shape waits, and physics makes no collider for it.

use std::fmt;

use glam::Vec3;
use rapier3d::parry::shape::{TriMesh, TriMeshBuilderError};
use rapier3d::prelude::{SharedShape, TriMeshFlags};
use serde::{Deserialize, Serialize};

use super::{Collider, ColliderShape};
use crate::closed::is_closed;

/// How triangles are cooked, those of a model and those that a game makes in code
/// ([`ColliderShape::TriMesh`], issue #1709): vertices at the same place are joined,
/// triangles without area and triangles that are there twice are dropped, and a contact at
/// an edge between two triangles pushes along the surface, on both sides of it. So a body
/// slides over a floor of many triangles without bumping at their edges, and a wall stops a
/// body from either side. A mesh of a model that is closed pushes to its outer side alone
/// ([`cook`]).
pub(crate) const TRIANGLE_COOKING: TriMeshFlags = TriMeshFlags::MERGE_DUPLICATE_VERTICES
    .union(TriMeshFlags::DELETE_DEGENERATE_TRIANGLES)
    .union(TriMeshFlags::DELETE_DUPLICATE_TRIANGLES)
    .union(TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED);

/// Cooks triangles for the library. Those of a mesh that closes round a volume and looks out
/// of it push only to its outer side (REQ-PHYS-049): the face at the end of a wall does not
/// throw back a body that has come along the wall. The triangles of any other mesh push to
/// both sides.
fn cook(vertices: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Result<SharedShape, TriMeshBuilderError> {
    // The library joins vertices whose numbers have the same bits, and zero also comes with a
    // sign: the sum with zero takes the sign away, and changes nothing else.
    let vertices = vertices.into_iter().map(|vertex| vertex + Vec3::ZERO);
    let mut mesh = TriMesh::with_flags(vertices.collect(), triangles, TRIANGLE_COOKING)?;
    // After the cooking, which joined the vertices at the same place.
    if is_closed(mesh.vertices(), mesh.indices()) {
        let two_sided = TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED;
        let one_sided = TRIANGLE_COOKING.difference(two_sided) | TriMeshFlags::FIX_INTERNAL_EDGES;
        // Fails only where the topology is asked for, which no flag here does.
        let _ = mesh.set_flags(one_sided);
    }
    Ok(SharedShape::new(mesh))
}

/// Which mesh of a model a collider is made from.
///
/// In a scene it is a number, the place of the mesh in the list of meshes of the file from
/// 0, or a text, the name of the mesh in the file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MeshOfModel {
    /// The place of the mesh in the list of meshes of the file, from 0.
    Index(usize),
    /// The name of the mesh in the file.
    Name(String),
}

impl fmt::Display for MeshOfModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Index(index) => write!(f, "mesh {index}"),
            Self::Name(name) => write!(f, "mesh '{name}'"),
        }
    }
}

/// The model and the mesh that a collider is made from, for
/// [`ColliderShape::ModelTriMesh`] and [`ColliderShape::ModelConvexHull`].
///
/// The shape is where the model is drawn: each mesh at the place that the nodes of the
/// file give it, and the whole with the `Transform` of the entity, scale included.
///
/// ```
/// use vibe_physics::{Collider, ColliderShape, MeshOfModel, ModelShape};
///
/// // The model that the `Mesh` of the entity draws, as triangles.
/// let floor = Collider::model_trimesh();
/// // The convex hull of the mesh "Rock" of another file.
/// let rock = ModelShape::file("models/rocks.glb").with_mesh(MeshOfModel::Name("Rock".into()));
/// let rock = Collider::new(ColliderShape::ModelConvexHull(rock));
/// ```
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelShape {
    /// The model file, by its path, as `Mesh::asset` names it. `None`: the model that the
    /// `Mesh` of the entity draws.
    pub model: Option<String>,
    /// The mesh of the model. `None`: every mesh that the model places.
    pub mesh: Option<MeshOfModel>,
    /// What the engine made for the model and the mesh. A scene does not hold it.
    #[serde(skip)]
    made: Option<Made>,
}

/// What the engine made of a model, and for which model and mesh.
#[derive(Clone)]
struct Made {
    model: Option<String>,
    mesh: Option<MeshOfModel>,
    convex: bool,
    /// `None` when no shape can be made.
    shape: Option<CookedShape>,
}

/// Where a shape made from a model is.
#[derive(Debug, Clone, Copy)]
pub enum ModelShapeState<'a> {
    /// The shape is not made yet. Physics makes no collider, and the body of the entity
    /// does not move until the shape is there.
    Waiting,
    /// The shape is made.
    Cooked(&'a CookedShape),
    /// No shape can be made: the model failed, or has no such mesh, or no triangle. The
    /// entity has no collider, and its body moves as a body without a collider.
    Failed,
}

impl ModelShape {
    /// The model that the `Mesh` of the entity draws, every mesh of it.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A model file, by its path, as `Mesh::asset` names it. Every mesh of it.
    #[must_use]
    pub fn file(path: impl Into<String>) -> Self {
        Self {
            model: Some(path.into()),
            ..Self::default()
        }
    }

    /// Only one mesh of the model.
    #[must_use]
    pub fn with_mesh(mut self, mesh: MeshOfModel) -> Self {
        self.mesh = Some(mesh);
        self
    }

    /// Where the shape is, as triangles or as a convex hull. A shape that was made for
    /// another model, another mesh or the other kind waits.
    #[must_use]
    pub fn state(&self, convex: bool) -> ModelShapeState<'_> {
        let Some(made) = &self.made else {
            return ModelShapeState::Waiting;
        };
        if made.model != self.model || made.mesh != self.mesh || made.convex != convex {
            return ModelShapeState::Waiting;
        }
        match &made.shape {
            Some(shape) => ModelShapeState::Cooked(shape),
            None => ModelShapeState::Failed,
        }
    }

    /// Gives the shape that was cooked for the model and the mesh. The engine calls this.
    pub fn set_cooked(&mut self, shape: CookedShape) {
        self.made = Some(self.made_with(shape.convex, Some(shape)));
    }

    /// Notes that no shape can be made of the kind. The engine calls this.
    pub fn set_failed(&mut self, convex: bool) {
        self.made = Some(self.made_with(convex, None));
    }

    /// Forgets what was made, for example because the entity draws another model. The
    /// engine calls this.
    pub fn set_waiting(&mut self) {
        self.made = None;
    }

    fn made_with(&self, convex: bool, shape: Option<CookedShape>) -> Made {
        Made {
            model: self.model.clone(),
            mesh: self.mesh.clone(),
            convex,
            shape,
        }
    }
}

impl fmt::Debug for ModelShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let made = match &self.made {
            None => "nothing",
            Some(Made { shape: None, .. }) => "failed",
            Some(Made { convex: true, .. }) => "convex hull",
            Some(Made { convex: false, .. }) => "triangles",
        };
        f.debug_struct("ModelShape")
            .field("model", &self.model)
            .field("mesh", &self.mesh)
            .field("made", &made)
            .finish()
    }
}

impl ColliderShape {
    /// The model of a shape made from a model, and whether the shape is its convex hull.
    /// `None` for the other shapes.
    #[must_use]
    pub fn model_shape(&self) -> Option<(&ModelShape, bool)> {
        match self {
            Self::ModelTriMesh(model) => Some((model, false)),
            Self::ModelConvexHull(model) => Some((model, true)),
            _ => None,
        }
    }

    /// The model of a shape made from a model, to change, and whether the shape is its
    /// convex hull. `None` for the other shapes.
    pub fn model_shape_mut(&mut self) -> Option<(&mut ModelShape, bool)> {
        match self {
            Self::ModelTriMesh(model) => Some((model, false)),
            Self::ModelConvexHull(model) => Some((model, true)),
            _ => None,
        }
    }

    /// Where a shape made from a model is. `None` for the other shapes.
    #[must_use]
    pub fn model_state(&self) -> Option<ModelShapeState<'_>> {
        let (model, convex) = self.model_shape()?;
        Some(model.state(convex))
    }
}

impl Collider {
    /// A collider of the triangles of the model that the `Mesh` of the entity draws, for a
    /// body that does not move: a floor, a wall, stairs.
    #[must_use]
    pub fn model_trimesh() -> Self {
        Self::new(ColliderShape::ModelTriMesh(ModelShape::new()))
    }

    /// A collider of the convex hull of the model that the `Mesh` of the entity draws, for
    /// a body that moves: a crate, a barrel.
    #[must_use]
    pub fn model_convex_hull() -> Self {
        Self::new(ColliderShape::ModelConvexHull(ModelShape::new()))
    }
}

/// A shape cooked from the points of a model, ready for the physics library.
///
/// Cooking can take long for a large mesh, so the engine does it on a thread. A copy shares
/// the data of the shape, so the entities with the same model, mesh and kind share one.
#[derive(Clone)]
pub struct CookedShape {
    shape: SharedShape,
    convex: bool,
}

impl CookedShape {
    /// Cooks triangles: each names three of the vertices by their place in the list.
    ///
    /// # Errors
    ///
    /// When there is no triangle, an index names no vertex, or every triangle is without
    /// area.
    pub fn triangles(vertices: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Result<Self, CookError> {
        if triangles.is_empty() {
            return Err(CookError::NoTriangle);
        }
        let count = vertices.len();
        let in_range = |index: &u32| usize::try_from(*index).is_ok_and(|i| i < count);
        if !triangles.iter().flatten().all(in_range) {
            return Err(CookError::IndexOutOfRange);
        }
        let shape = cook(vertices, triangles);
        let shape = shape.map_err(|error| CookError::Triangles(error.to_string()))?;
        Ok(Self {
            shape,
            convex: false,
        })
    }

    /// Cooks the convex hull of points.
    ///
    /// # Errors
    ///
    /// When the points do not span a volume: fewer than four, or all in one plane.
    pub fn convex_hull(points: &[Vec3]) -> Result<Self, CookError> {
        let shape = SharedShape::convex_hull(points).ok_or(CookError::Flat)?;
        Ok(Self {
            shape,
            convex: true,
        })
    }

    /// Whether this is a convex hull, and not triangles.
    #[must_use]
    pub fn is_convex(&self) -> bool {
        self.convex
    }

    /// The shape for the library.
    pub(crate) fn shared(&self) -> &SharedShape {
        &self.shape
    }
}

impl fmt::Debug for CookedShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = if self.convex {
            "convex hull"
        } else {
            "triangles"
        };
        write!(f, "CookedShape({kind})")
    }
}

/// Why a shape cannot be cooked.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CookError {
    /// The mesh has no triangle.
    #[error("the mesh has no triangle")]
    NoTriangle,
    /// A triangle names a vertex that the mesh does not have.
    #[error("a triangle names a vertex that the mesh does not have")]
    IndexOutOfRange,
    /// The library refused the triangles.
    #[error("the triangles cannot be used: {0}")]
    Triangles(String),
    /// The points do not span a volume, so they have no convex hull.
    #[error("the points do not span a volume, so they have no convex hull")]
    Flat,
}
