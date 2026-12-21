//! The points of the meshes of a model that a collider is made from, and their cooking.
//! This runs on the thread that cooks (REQ-PHYS-028).

use glam::{Mat4, Vec3};
use vibe_assets::{GltfPrimitive, GltfScene};
use vibe_physics::{CookedShape, MeshOfModel};

/// Cooks the triangles, or the convex hull, of the meshes of `model` that `mesh` names, or
/// of every mesh that the model places.
///
/// A mesh is where the nodes of the file place it, as it is drawn. A named mesh that no
/// node places is taken at the origin of the model.
pub fn cook_model_collider(
    model: &GltfScene,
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
    model: &GltfScene,
    mesh: Option<&MeshOfModel>,
) -> Result<Vec<(usize, Mat4)>, String> {
    let placed = model
        .nodes
        .iter()
        .map(|node| (node.mesh_index, Mat4::from_cols_array_2d(&node.transform)));
    let Some(mesh) = mesh else {
        let placed: Vec<_> = placed.collect();
        if placed.is_empty() {
            return Err("the model places no mesh".to_owned());
        }
        return Ok(placed);
    };
    let index = index_of(model, mesh).ok_or(format!("the model has no {mesh}"))?;
    let placed: Vec<_> = placed.filter(|(placed, _)| *placed == index).collect();
    if placed.is_empty() {
        return Ok(vec![(index, Mat4::IDENTITY)]);
    }
    Ok(placed)
}

/// The points of every placed mesh in the space of the model, and the triangles.
pub(crate) fn points(
    model: &GltfScene,
    placed: &[(usize, Mat4)],
) -> Result<(Vec<Vec3>, Vec<[u32; 3]>), String> {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for (mesh, transform) in placed {
        let primitives = model.meshes.get(*mesh).map(|mesh| &mesh.primitives);
        for primitive in primitives.into_iter().flatten() {
            let first = u32::try_from(vertices.len()).map_err(|_| too_many())?;
            let positions = primitive.positions.iter();
            vertices.extend(positions.map(|at| transform.transform_point3(Vec3::from(*at))));
            add_triangles(&mut triangles, primitive, first)?;
        }
    }
    Ok((vertices, triangles))
}

/// Adds the triangles of a primitive whose first vertex is at `first`. Indices that do not
/// fill a last triangle are left out.
fn add_triangles(
    triangles: &mut Vec<[u32; 3]>,
    primitive: &GltfPrimitive,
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
fn index_of(model: &GltfScene, mesh: &MeshOfModel) -> Option<usize> {
    match mesh {
        MeshOfModel::Index(index) => (*index < model.meshes.len()).then_some(*index),
        MeshOfModel::Name(name) => model
            .meshes
            .iter()
            .position(|mesh| mesh.name.as_deref() == Some(name.as_str())),
    }
}
