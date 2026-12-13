//! What the engine adds to the boxes of the entities of a world (REQ-SCENE-033): the box
//! of a model file, and the box of a collider.

use glam::{Mat4, Vec3};
use vibe_assets::{AssetReader, AssetRoot, GltfLoader, GltfScene};
use vibe_physics::{Collider, ColliderShape};
use vibe_scene::{AxisBox, Extent, ModelBoxes};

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
    ModelBoxes::new(move |file| {
        let model = GltfLoader::load_with(&reader, root.file_of(file));
        Ok(box_of_model(&model.map_err(|error| error.to_string())?))
    })
}

/// The box around the meshes of a model, each where its node places it. A model without a
/// mesh has a box with no size.
fn box_of_model(model: &GltfScene) -> AxisBox {
    let points = model.nodes.iter().flat_map(|node| {
        let place = Mat4::from_cols_array_2d(&node.transform);
        let mesh = model.meshes.get(node.mesh_index);
        let primitives = mesh.into_iter().flat_map(|mesh| &mesh.primitives);
        let positions = primitives.flat_map(|primitive| &primitive.positions);
        positions.map(move |position| place.transform_point3(Vec3::from(*position)))
    });
    AxisBox::around(points).unwrap_or(AxisBox::at(Vec3::ZERO))
}

/// What a collider adds to the box of its entity: the box of its shape, which moves, turns
/// and scales with the entity as the collider does. A shape made from a model adds nothing.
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
        // The points are in the model, which the box of its `Mesh` covers.
        ColliderShape::ModelTriMesh(_) | ColliderShape::ModelConvexHull(_) => None,
    };
    found.map(Extent::Local)
}
