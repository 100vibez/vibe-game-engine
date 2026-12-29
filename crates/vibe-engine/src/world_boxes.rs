//! What the engine adds to the boxes of the entities of a world (REQ-SCENE-033): the box
//! of a model file, and the box of a collider.

use glam::{Mat4, Vec3};
use vibe_assets::{read_model, AssetReader, AssetRoot, Model};
use vibe_physics::{Collider, ColliderShape, MeshOfModel};
use vibe_scene::{AxisBox, Extent, ModelBoxes, ModelMesh, PlacedBounds};

/// The boxes of model files, for [`EntityBoxes::of`](vibe_scene::EntityBoxes::of).
///
/// A model is named as a `Mesh` names it: by its path against the asset root. Its file is
/// read through `reader` and decoded, and the box holds the meshes of the model where the
/// file places them. A file that cannot be read, or is not a model, is the error of the
/// box.
///
/// ```
/// use vibe_engine::assets::{AssetReader, AssetRoot};
/// use vibe_engine::scene::{EntityBoxes, SceneDocument, SceneSources};
/// use vibe_engine::{component_registry, model_boxes};
///
/// let models = model_boxes(&AssetRoot::default(), &AssetReader::default());
/// let scene = SceneDocument::new("Empty");
/// let boxes = EntityBoxes::of(&scene, &SceneSources::files(), &component_registry(), &models);
/// assert!(boxes.expect("the scene is valid").is_empty());
/// ```
#[must_use]
pub fn model_boxes(root: &AssetRoot, reader: &AssetReader) -> ModelBoxes {
    let (root, reader) = (root.clone(), reader.clone());
    let (placed_root, placed_reader) = (root.clone(), reader.clone());
    ModelBoxes::new(move |file| {
        let model = read_model(&reader, root.file_of(file));
        Ok(box_of_model(&model.map_err(|error| error.to_string())?))
    })
    .with_placed(move |file, mesh| {
        let model = read_model(&placed_reader, placed_root.file_of(file))
            .map_err(|error| error.to_string())?;
        let mesh = mesh.map(|mesh| match mesh {
            ModelMesh::Index(index) => MeshOfModel::Index(*index),
            ModelMesh::Name(name) => MeshOfModel::Name(name.clone()),
        });
        let places = crate::model_colliders::geometry::placed(&model, mesh.as_ref())?;
        let (points, _) = crate::model_colliders::geometry::points(&model, &places)?;
        AxisBox::around(points).ok_or_else(|| "the collider model has no vertices".to_owned())
    })
}

/// The box around the meshes of a model, each where its node places it. A model without a
/// mesh has a box with no size.
fn box_of_model(model: &Model) -> AxisBox {
    let points = model.placed_meshes().into_iter().flat_map(|node| {
        let place = Mat4::from_cols_array_2d(&node.transform);
        let mesh = model.meshes.get(node.mesh_index);
        let primitives = mesh.into_iter().flat_map(|mesh| &mesh.parts);
        let positions = primitives.flat_map(|primitive| &primitive.positions);
        positions.map(move |position| place.transform_point3(Vec3::from(*position)))
    });
    AxisBox::around(points).unwrap_or(AxisBox::at(Vec3::ZERO))
}

/// What a collider adds to the box of its entity: the box of its shape, which moves, turns
/// and scales with the entity as the collider does, including a separate model.
pub(crate) fn extent_of_collider(collider: &Collider) -> Option<Extent> {
    let upright = |radius: f32, half_height: f32| {
        let corner = Vec3::new(radius, half_height, radius);
        Some(AxisBox {
            min: -corner,
            max: corner,
        })
    };
    let found = match &collider.shape {
        ColliderShape::Box { half_extents } => Some(AxisBox {
            min: -*half_extents,
            max: *half_extents,
        }),
        ColliderShape::Sphere { radius } => upright(*radius, *radius),
        ColliderShape::Capsule {
            half_height,
            radius,
        } => upright(*radius, half_height + radius),
        ColliderShape::Cylinder {
            half_height,
            radius,
        }
        | ColliderShape::Cone {
            half_height,
            radius,
        } => upright(*radius, *half_height),
        ColliderShape::ConvexHull { points } => AxisBox::around(points.iter().copied()),
        ColliderShape::TriMesh { vertices, .. } => AxisBox::around(vertices.iter().copied()),
        ColliderShape::Heights(heights) => heights.half_extents().map(|(half, middle)| AxisBox {
            min: Vec3::Y * middle - half,
            max: Vec3::Y * middle + half,
        }),
        ColliderShape::ModelTriMesh(model) | ColliderShape::ModelConvexHull(model) => {
            let mesh = model.mesh.as_ref().map(|mesh| match mesh {
                MeshOfModel::Index(index) => ModelMesh::Index(*index),
                MeshOfModel::Name(name) => ModelMesh::Name(name.clone()),
            });
            return Some(placed(
                collider,
                PlacedBounds::Model {
                    file: model.model.clone(),
                    mesh,
                },
            ));
        }
    };
    found.map(|local| placed(collider, PlacedBounds::Box(local)))
}

fn placed(collider: &Collider, bounds: PlacedBounds) -> Extent {
    Extent::Placed {
        bounds,
        position: collider.local_position,
        rotation: collider.local_rotation(),
    }
}
