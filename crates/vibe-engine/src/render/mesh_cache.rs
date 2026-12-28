//! GPU meshes for primitives, and the mesh data of imported models.

use std::collections::BTreeMap;

use glam::{Mat3, Mat4, Vec2, Vec3};
use vibe_assets::{MeshPart, Model};
use vibe_renderer::vertex::Vertex;
use vibe_renderer::{GpuMesh, MeshData, PrimitiveType};

use super::mesh_parts::{divided, Edges};

/// Creates the GPU meshes of primitive shapes on first use and keeps them.
#[derive(Default)]
pub struct MeshCache {
    primitives: Vec<Shape>,
}

/// A primitive shape, and its GPU meshes by the parts into which each edge is divided.
struct Shape {
    primitive: PrimitiveType,
    edges: Edges,
    meshes: Vec<(u32, GpuMesh)>,
}

impl MeshCache {
    /// Returns the GPU mesh of a primitive shape. Its triangles are divided when the scale
    /// in `transform` makes them long (REQ-RND-120).
    pub fn primitive(
        &mut self,
        device: &wgpu::Device,
        primitive: &PrimitiveType,
        transform: Mat4,
    ) -> GpuMesh {
        let known = self
            .primitives
            .iter()
            .position(|shape| shape.primitive == *primitive);
        let index = known.unwrap_or_else(|| {
            self.primitives.push(Shape {
                primitive: primitive.clone(),
                edges: Edges::of(&MeshData::from_primitive(primitive)),
                meshes: Vec::new(),
            });
            self.primitives.len() - 1
        });
        let shape = &mut self.primitives[index];
        let parts = shape.edges.parts(transform);
        if let Some((_, mesh)) = shape.meshes.iter().find(|(key, _)| *key == parts) {
            return mesh.clone();
        }
        let data = divided(&MeshData::from_primitive(primitive), parts);
        let mesh = GpuMesh::from_mesh_data(device, &data);
        shape.meshes.push((parts, mesh.clone()));
        mesh
    }

    /// Of a primitive shape whose mesh was asked for: what decides into how many parts its
    /// triangles are divided, and into how many `transform` divides them.
    pub fn parts(&self, primitive: &PrimitiveType, transform: Mat4) -> Option<(Edges, u32)> {
        let shape = self
            .primitives
            .iter()
            .find(|shape| shape.primitive == *primitive)?;
        Some((shape.edges, shape.edges.parts(transform)))
    }
}

/// Merges everything that uses the same material, by the index of the material
/// in the file.
pub(super) fn merge_by_material(scene: &Model) -> BTreeMap<Option<usize>, MeshData> {
    let mut merged = BTreeMap::new();
    for node in scene.placed_meshes() {
        let transform = Mat4::from_cols_array_2d(&node.transform);
        for primitive in &scene.meshes[node.mesh_index].parts {
            let mesh = merged
                .entry(primitive.material_index)
                .or_insert_with(|| MeshData {
                    vertices: Vec::new(),
                    indices: Vec::new(),
                });
            append_primitive(mesh, primitive, transform);
        }
    }
    merged
}

fn append_primitive(merged: &mut MeshData, primitive: &MeshPart, transform: Mat4) {
    let positions: Vec<Vec3> = primitive
        .positions
        .iter()
        .map(|p| transform.transform_point3(Vec3::from(*p)))
        .collect();
    let mut indices = primitive
        .indices
        .clone()
        .unwrap_or_else(|| (0..positions.len() as u32).collect());
    indices.truncate(indices.len() / 3 * 3);
    if indices.iter().any(|i| *i as usize >= positions.len()) {
        log::warn!("Skipping a glTF primitive with invalid indices");
        return;
    }
    // Mirrored nodes turn triangles inside out.
    if transform.determinant() < 0.0 {
        indices
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .for_each(|t| t.swap(1, 2));
    }

    let normals = match &primitive.normals {
        Some(normals) => {
            let matrix = Mat3::from_mat4(transform).inverse().transpose();
            normals
                .iter()
                .map(|n| (matrix * Vec3::from(*n)).normalize_or_zero())
                .collect()
        }
        None => smooth_normals(&positions, &indices),
    };
    let uvs: Vec<Vec2> = match &primitive.uvs {
        Some(uvs) => uvs.iter().copied().map(Vec2::from).collect(),
        None => vec![Vec2::ZERO; positions.len()],
    };
    let tangents = tangents(&positions, &normals, &uvs, &indices);

    let base = merged.vertices.len() as u32;
    for (i, position) in positions.iter().enumerate() {
        merged.vertices.push(Vertex {
            position: position.to_array(),
            normal: normals[i].to_array(),
            uv: uvs[i].to_array(),
            tangent: tangents[i],
        });
    }
    merged.indices.extend(indices.iter().map(|i| base + i));
}

/// Averages triangle normals per vertex, weighted by triangle area.
fn smooth_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|i| triangle[i] as usize);
        let normal = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        for vertex in [a, b, c] {
            normals[vertex] += normal;
        }
    }
    normals.iter().map(|n| n.normalize_or(Vec3::Y)).collect()
}

/// Derives tangents from the UV layout, as normal mapping needs.
fn tangents(positions: &[Vec3], normals: &[Vec3], uvs: &[Vec2], indices: &[u32]) -> Vec<[f32; 4]> {
    let mut along_u = vec![Vec3::ZERO; positions.len()];
    let mut along_v = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|i| triangle[i] as usize);
        let (edge1, edge2) = (positions[b] - positions[a], positions[c] - positions[a]);
        let (uv1, uv2) = (uvs[b] - uvs[a], uvs[c] - uvs[a]);
        let area = uv1.x * uv2.y - uv2.x * uv1.y;
        if area.abs() < 1e-12 {
            continue;
        }
        for vertex in [a, b, c] {
            along_u[vertex] += (edge1 * uv2.y - edge2 * uv1.y) / area;
            along_v[vertex] += (edge2 * uv1.x - edge1 * uv2.x) / area;
        }
    }
    (0..positions.len())
        .map(|i| {
            let normal = normals[i];
            let tangent = (along_u[i] - normal * normal.dot(along_u[i]))
                .try_normalize()
                .unwrap_or_else(|| normal.any_orthonormal_vector());
            // As in glTF, the bitangent points to the top of the image, against V.
            let handedness = if normal.cross(tangent).dot(along_v[i]) > 0.0 {
                -1.0
            } else {
                1.0
            };
            tangent.extend(handedness).to_array()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-004
    #[test]
    fn imported_tangents_follow_the_gltf_convention() {
        // A square facing +Z. V grows downwards, so the top of the image is +Y.
        let positions = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let normals = [Vec3::Z; 4];
        let indices = [0, 1, 2, 0, 2, 3];
        let uvs = [Vec2::Y, Vec2::ONE, Vec2::X, Vec2::ZERO];
        // The second layout is mirrored, as models often are to save texture space.
        let mirrored = uvs.map(|uv| Vec2::new(1.0 - uv.x, uv.y));
        for (uvs, along_u) in [(uvs, Vec3::X), (mirrored, Vec3::NEG_X)] {
            for tangent in tangents(&positions, &normals, &uvs, &indices) {
                let direction = Vec3::new(tangent[0], tangent[1], tangent[2]);
                let bitangent = Vec3::Z.cross(direction) * tangent[3];
                assert!(direction.abs_diff_eq(along_u, 1e-5), "{direction}");
                assert!(bitangent.abs_diff_eq(Vec3::Y, 1e-5), "{bitangent}");
            }
        }
    }
}
