//! Simplified meshes for rays.

use std::collections::{HashMap, HashSet};

use glam::{IVec3, Mat4, Vec3};

use crate::objects::Bounds;
use crate::vertex::Vertex;

use super::TraceTriangle;

/// Triangles that a simplified mesh has at most. Light changes slowly over a surface, so
/// that much less detail is needed than in the picture.
const MAX_TRIANGLES: usize = 8_000;
/// Cells along the longest side of a mesh at first.
const FIRST_CELLS: f32 = 512.0;

/// A coarse copy of a mesh.
///
/// Vertices in the same cell of a grid become one (vertex clustering, Rossignac and
/// Borrel 1993). Parts of the mesh that share a vertex stay connected, so that walls do
/// not get gaps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProxyMesh {
    triangles: Vec<[Vec3; 3]>,
}

impl ProxyMesh {
    /// Simplifies a mesh. Small meshes are kept as they are.
    #[must_use]
    pub fn new(vertices: &[Vertex], indices: &[u32]) -> Self {
        let position = |index: &u32| Vec3::from(vertices[*index as usize].position);
        let triangles = indices.as_chunks::<3>().0;
        if triangles.len() <= MAX_TRIANGLES {
            let corners = triangles.iter().map(|t| t.each_ref().map(position));
            return Self {
                triangles: corners.collect(),
            };
        }
        let bounds = Bounds::around(indices.iter().map(position));
        let mut cell = 2.0 * bounds.radius / FIRST_CELLS;
        loop {
            let result = cluster(triangles, &position, cell);
            if result.len() <= MAX_TRIANGLES {
                return Self { triangles: result };
            }
            // A surface has four times fewer cells when they are twice as large.
            let too_many = result.len() as f32 / MAX_TRIANGLES as f32;
            cell *= too_many.sqrt().clamp(1.05, 4.0);
        }
    }

    #[must_use]
    pub fn triangles(&self) -> &[[Vec3; 3]] {
        &self.triangles
    }
}

/// Moves all vertices in a cell to their average, and drops what becomes flat.
fn cluster(triangles: &[[u32; 3]], position: &impl Fn(&u32) -> Vec3, cell: f32) -> Vec<[Vec3; 3]> {
    let cell_of = |index: &u32| (position(index) / cell).floor().as_ivec3();
    let mut sums: HashMap<IVec3, (Vec3, f32)> = HashMap::new();
    for index in triangles.iter().flatten() {
        let sum = sums.entry(cell_of(index)).or_default();
        sum.0 += position(index);
        sum.1 += 1.0;
    }
    let mut known = HashSet::new();
    let mut result = Vec::new();
    for triangle in triangles {
        let cells = triangle.each_ref().map(cell_of);
        if cells[0] == cells[1] || cells[1] == cells[2] || cells[2] == cells[0] {
            continue;
        }
        // The same triangle can come from several, and begins with any corner.
        let mut key = cells.map(|cell| cell.to_array());
        let first = (0..3).min_by_key(|i| key[*i]).unwrap_or(0);
        key.rotate_left(first);
        if known.insert(key) {
            result.push(cells.map(|cell| {
                let (sum, count) = sums[&cell];
                sum / count
            }));
        }
    }
    result
}

/// An object as rays see it.
#[derive(Debug, Clone)]
pub struct TraceObject {
    pub mesh: std::sync::Arc<ProxyMesh>,
    /// Row of the object in the table.
    pub row: u32,
    /// Average colour of the surface.
    pub albedo: Vec3,
    /// Light that the surface sends out.
    pub emissive: Vec3,
}

impl TraceObject {
    /// The triangles in the world.
    pub fn triangles(&self, transform: Mat4) -> impl Iterator<Item = TraceTriangle> + '_ {
        let mirrored = transform.determinant() < 0.0;
        self.mesh.triangles().iter().map(move |corners| {
            let [a, b, c] = corners.map(|corner| transform.transform_point3(corner));
            // Mirroring turns triangles inside out.
            let (b, c) = if mirrored { (c, b) } else { (b, c) };
            TraceTriangle::new([a, b, c], self.albedo, self.emissive)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed ball with many triangles.
    fn ball(rings: u32) -> (Vec<Vertex>, Vec<u32>) {
        let around = rings * 2;
        let vertices = (0..=rings)
            .flat_map(|ring| (0..around).map(move |step| (ring, step)))
            .map(|(ring, step)| {
                let polar = std::f32::consts::PI * ring as f32 / rings as f32;
                let turn = std::f32::consts::TAU * step as f32 / around as f32;
                let position = Vec3::new(
                    polar.sin() * turn.cos(),
                    polar.cos(),
                    polar.sin() * turn.sin(),
                );
                Vertex {
                    position: position.to_array(),
                    normal: position.to_array(),
                    uv: [0.0; 2],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                }
            })
            .collect();
        let index = |ring: u32, step: u32| ring * around + step % around;
        let indices = (0..rings)
            .flat_map(|ring| (0..around).map(move |step| (ring, step)))
            .flat_map(|(r, s)| {
                let (a, b) = (index(r, s), index(r, s + 1));
                let (c, d) = (index(r + 1, s), index(r + 1, s + 1));
                [a, b, c, b, d, c]
            })
            .collect();
        (vertices, indices)
    }

    #[test]
    fn small_meshes_are_not_changed() {
        let (vertices, indices) = ball(8);
        let mesh = ProxyMesh::new(&vertices, &indices);
        assert_eq!(mesh.triangles().len(), indices.len() / 3);
    }

    #[test]
    fn large_meshes_keep_their_shape() {
        let (vertices, indices) = ball(160);
        let mesh = ProxyMesh::new(&vertices, &indices);
        let count = mesh.triangles().len();
        assert!(
            (MAX_TRIANGLES / 8..=MAX_TRIANGLES).contains(&count),
            "{count}"
        );
        // The volume of a closed mesh is the sum over its triangles. A hole or a
        // triangle that is inside out would change it.
        let volume: f32 = mesh
            .triangles()
            .iter()
            .map(|[a, b, c]| a.dot(b.cross(*c)) / 6.0)
            .sum();
        let expected = 4.0 / 3.0 * std::f32::consts::PI;
        assert!(
            (volume.abs() - expected).abs() < 0.05 * expected,
            "{volume}"
        );
    }
}
