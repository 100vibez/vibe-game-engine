//! The points of the meshes of a model that a collider is made from, and their cooking.
//! This runs on the thread that cooks (REQ-PHYS-028).

use glam::{Mat4, Vec3};
use vibe_assets::{MeshPart, Model};
use vibe_physics::{CookedShape, MeshOfModel};

/// Cooks the triangles, or the convex hull, of the meshes of `model` that `mesh` names, or
/// of every mesh that the model places.
///
/// A mesh is where the nodes of the file place it, as it is drawn. A named mesh that no
/// node places is taken at the origin of the model.
pub fn cook_model_collider(
    model: &Model,
    mesh: Option<&MeshOfModel>,
    convex: bool,
) -> Result<CookedShape, String> {
    let placed = placed(model, mesh)?;
    let (vertices, triangles) = points(model, &placed)?;
    let cooked = if convex {
        CookedShape::convex_hull(&vertices)
    } else {
        CookedShape::triangles(vertices, triangles)
    };
    cooked.map_err(|error| error.to_string())
}

/// The meshes that are used, each with a place where the model puts it.
pub(crate) fn placed(
    model: &Model,
    mesh: Option<&MeshOfModel>,
) -> Result<Vec<(usize, Mat4)>, String> {
    let placed = model
        .placed_meshes()
        .into_iter()
        .map(|node| (node.mesh_index, Mat4::from_cols_array_2d(&node.transform)));
    let Some(mesh) = mesh else {
        let placed: Vec<_> = placed.collect();
        if placed.is_empty() {
            return Err("the model places no mesh".to_owned());
        }
        return Ok(placed);
    };
    let index = index_of(model, mesh).ok_or(format!("the model has no {mesh}"))?;
    // The game may name a mesh of a coarser level.
    let named = model.meshes_in_levels().into_iter().map(|(node, _)| node);
    let placed = named.filter(|node| node.mesh_index == index);
    let placed = placed.map(|node| (index, Mat4::from_cols_array_2d(&node.transform)));
    let placed: Vec<_> = placed.collect();
    if placed.is_empty() {
        return Ok(vec![(index, Mat4::IDENTITY)]);
    }
    Ok(placed)
}

/// The points of every placed mesh in the space of the model, and the triangles.
///
/// A placement that mirrors a mesh turns the way its triangles are wound. They are wound
/// back there, so that their front stays the outer side: a closed mesh pushes only to that
/// side (REQ-PHYS-049).
pub(crate) fn points(
    model: &Model,
    placed: &[(usize, Mat4)],
) -> Result<(Vec<Vec3>, Vec<[u32; 3]>), String> {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for (mesh, transform) in placed {
        let is_mirrored = transform.determinant() < 0.0;
        let before = triangles.len();
        let primitives = model.meshes.get(*mesh).map(|mesh| &mesh.parts);
        for primitive in primitives.into_iter().flatten() {
            let first = u32::try_from(vertices.len()).map_err(|_| too_many())?;
            let positions = primitive.positions.iter();
            vertices.extend(positions.map(|at| transform.transform_point3(Vec3::from(*at))));
            add_triangles(&mut triangles, primitive, first)?;
        }
        if is_mirrored {
            for triangle in &mut triangles[before..] {
                triangle.swap(1, 2);
            }
        }
    }
    Ok((vertices, triangles))
}

/// Adds the triangles of a primitive whose first vertex is at `first`. Indices that do not
/// fill a last triangle are left out.
fn add_triangles(
    triangles: &mut Vec<[u32; 3]>,
    primitive: &MeshPart,
    first: u32,
) -> Result<(), String> {
    let count = u32::try_from(primitive.positions.len()).map_err(|_| too_many())?;
    let in_order: Vec<u32>;
    let indices = match &primitive.indices {
        Some(indices) => indices,
        None => {
            in_order = (0..count).collect();
            &in_order
        }
    };
    for triangle in indices.as_chunks::<3>().0 {
        if triangle.iter().any(|index| *index >= count) {
            return Err("a triangle names a vertex that the mesh does not have".to_owned());
        }
        let at = |corner: u32| corner.checked_add(first).ok_or_else(too_many);
        triangles.push([at(triangle[0])?, at(triangle[1])?, at(triangle[2])?]);
    }
    Ok(())
}

fn too_many() -> String {
    "the mesh has more vertices than a collider can hold".to_owned()
}

/// The place of a mesh in the list of meshes of the model.
fn index_of(model: &Model, mesh: &MeshOfModel) -> Option<usize> {
    match mesh {
        MeshOfModel::Index(index) => (*index < model.meshes.len()).then_some(*index),
        MeshOfModel::Name(name) => model
            .meshes
            .iter()
            .position(|mesh| mesh.name.as_deref() == Some(name.as_str())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_assets::{MeshInModel, ModelNode};

    /// A block of 2 by 4 by 6 m whose triangles look outward, with the corners of each
    /// triangle of its own when `is_indexed` is not set.
    fn block(is_indexed: bool) -> MeshPart {
        let corner = |n: u32| {
            let side = |bit: u32| if n & bit == 0 { -1.0 } else { 1.0 };
            [side(1), side(2) * 2.0, side(4) * 3.0]
        };
        let faces = [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ];
        let halves = |[a, b, c, d]: [u32; 4]| [a, b, c, a, c, d];
        let indices: Vec<u32> = faces.into_iter().flat_map(halves).collect();
        let (positions, indices) = if is_indexed {
            ((0..8).map(corner).collect(), Some(indices))
        } else {
            (indices.into_iter().map(corner).collect(), None)
        };
        MeshPart {
            positions,
            indices,
            ..MeshPart::default()
        }
    }

    /// The volume in triangles, counted by the way they are wound: above zero when they look
    /// outward.
    fn volume(vertices: &[Vec3], triangles: &[[u32; 3]]) -> f32 {
        let part = |triangle: &[u32; 3]| {
            let [a, b, c] = triangle.map(|at| vertices[at as usize]);
            a.dot(b.cross(c)) / 6.0
        };
        triangles.iter().map(part).sum()
    }

    // REQ-PHYS-049, criterion 8
    #[test]
    fn req_phys_049_a_mirrored_placement_keeps_the_outside_outside() {
        let mirrored = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        let through_a_point = Mat4::from_scale(Vec3::NEG_ONE);
        let turned = Mat4::from_scale(Vec3::new(-2.0, -1.0, 0.5));
        for is_indexed in [true, false] {
            let mut model = Model::default();
            model.meshes.push(MeshInModel {
                name: None,
                parts: vec![block(is_indexed)],
            });
            for place in [Mat4::IDENTITY, mirrored, through_a_point, turned] {
                let (vertices, triangles) = points(&model, &[(0, place)]).expect("a block");
                let volume = volume(&vertices, &triangles);
                assert!((volume - 48.0).abs() < 0.01, "{volume} with {place}");
            }
            // One that is mirrored beside one that is not: each by itself.
            let beside = Mat4::from_translation(Vec3::Y * 50.0) * mirrored;
            let both = points(&model, &[(0, Mat4::IDENTITY), (0, beside)]);
            let (vertices, triangles) = both.expect("two blocks");
            let (one, other) = triangles.split_at(12);
            assert!((volume(&vertices, one) - 48.0).abs() < 0.01);
            assert!((volume(&vertices, other) - 48.0).abs() < 0.01);
        }
    }

    // REQ-RND-155, criterion 9
    #[test]
    fn req_rnd_155_a_collider_has_the_finest_level_or_the_mesh_that_is_named() {
        let mut model = Model::default();
        for (index, name) in ["rock_LOD0", "rock_LOD1"].into_iter().enumerate() {
            model.meshes.push(MeshInModel {
                name: Some(format!("mesh {index}")),
                parts: Vec::new(),
            });
            let place = Mat4::from_translation(Vec3::X * index as f32);
            model.nodes.push(ModelNode {
                name: Some(name.to_owned()),
                ..ModelNode::of_mesh(index, place.to_cols_array_2d())
            });
        }
        let whole = placed(&model, None).expect("a mesh");
        assert_eq!(whole, [(0, Mat4::IDENTITY)]);
        let coarse = MeshOfModel::Name("mesh 1".to_owned());
        let named = placed(&model, Some(&coarse)).expect("a mesh");
        assert_eq!(named, [(1, Mat4::from_translation(Vec3::X))]);
    }
}
