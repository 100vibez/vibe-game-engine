//! The corners of a mesh that may have level water in a part of it (REQ-RND-163).

use glam::Vec3;

use super::{GpuMesh, MeshChunk, ProxyMesh};
use crate::vertex::Vertex;

/// A chunk that is thinner than this part of its size may be water. Water is level to 0.1 mm, so
/// this finds every sheet that is larger than 20 cm.
const THIN: f32 = 0.001;

/// The triangles of a mesh, in the order of its index buffer. Few meshes keep them, since they
/// take memory.
pub struct Corners {
    places: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
}

impl Corners {
    /// Of a mesh that may be water in some of its chunks and something else in the others.
    pub(super) fn of(vertices: &[Vertex], indices: &[u32], chunks: &[MeshChunk]) -> Option<Self> {
        let is_thin = |chunk: &MeshChunk| {
            let bounds = &chunk.bounds;
            bounds.half_size.min_element() <= THIN * bounds.radius
        };
        (chunks.len() > 1 && chunks.iter().any(is_thin)).then(|| Self {
            places: vertices.iter().map(|v| v.position.into()).collect(),
            triangles: indices.as_chunks::<3>().0.to_vec(),
        })
    }

    /// The simplified copy of these chunks alone.
    fn proxy_of<'a>(&self, chunks: impl Iterator<Item = &'a MeshChunk>) -> ProxyMesh {
        let triangles = chunks.flat_map(|chunk| {
            let (start, end) = (chunk.indices.start / 3, chunk.indices.end / 3);
            &self.triangles[start as usize..end as usize]
        });
        let triangles: Vec<_> = triangles.copied().collect();
        ProxyMesh::of(&triangles, |index: &u32| self.places[*index as usize])
    }
}

impl GpuMesh {
    /// The simplified copy of these chunks alone, if the mesh keeps its corners. A corner of the
    /// copy is the average of several, and none of them is of another chunk.
    #[must_use]
    pub fn proxy_of<'a>(&self, chunks: impl Iterator<Item = &'a MeshChunk>) -> Option<ProxyMesh> {
        Some(self.corners.as_ref()?.proxy_of(chunks))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::split_into_chunks;

    /// Two grids of 100 x 100 cells of 1 m, 10 cm apart, the second one 0.5 m higher. Every
    /// other row of corners is `waves` above the rest.
    fn two_grids(waves: f32) -> (Vec<Vertex>, Vec<u32>) {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        for (left, height) in [(0.0, 0.0), (100.1, 0.5)] {
            let first = vertices.len() as u32;
            vertices.extend((0..101 * 101).map(|place| {
                let (column, row) = (place % 101, place / 101);
                let y = height + waves * (row % 2) as f32;
                Vertex {
                    position: [left + column as f32, y, row as f32],
                    normal: [0.0, 1.0, 0.0],
                    uv: [0.0; 2],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                }
            }));
            indices.extend((0..100 * 100).flat_map(|cell| {
                let corner = first + cell / 100 * 101 + cell % 100;
                [
                    corner,
                    corner + 101,
                    corner + 1,
                    corner + 1,
                    corner + 101,
                    corner + 102,
                ]
            }));
        }
        (vertices, indices)
    }

    // REQ-RND-163, criterion 4
    #[test]
    fn req_rnd_163_no_level_of_the_copy_has_a_corner_of_a_piece_that_is_left_out() {
        let (vertices, mut indices) = two_grids(0.0);
        let chunks = split_into_chunks(&vertices, &mut indices);
        let corners = Corners::of(&vertices, &indices, &chunks).expect("flat pieces");
        let is_high = |chunk: &&MeshChunk| chunk.bounds.center.y > 0.25;
        let copy = corners.proxy_of(chunks.iter().filter(is_high));
        let counts: Vec<_> = copy.levels().iter().map(Vec::len).collect();
        assert!(
            matches!(counts[..], [a, b, c] if a > b && b > c && c > 0),
            "{counts:?}"
        );
        for corner in copy.levels().iter().flatten().flatten() {
            assert!(
                (corner.y - 0.5).abs() < 1e-4 && corner.x > 100.0,
                "{corner}"
            );
        }
    }

    #[test]
    fn only_a_mesh_with_flat_pieces_keeps_its_corners() {
        let keeps = |(vertices, mut indices): (Vec<Vertex>, Vec<u32>)| {
            let chunks = split_into_chunks(&vertices, &mut indices);
            Corners::of(&vertices, &indices, &chunks).is_some()
        };
        assert!(keeps(two_grids(0.0)));
        assert!(!keeps(two_grids(0.3)));
    }
}
