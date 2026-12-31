//! Whether triangles close round a volume (REQ-PHYS-049).
//!
//! The faces of a closed mesh have an outside. A body that has passed the end of a wall by
//! its nose lies behind the face at that end, and is no nearer to being in the wall for it.
//! So a closed mesh pushes only to its outer side, and a mesh that is open anywhere, like a
//! ground, to both sides.

use std::collections::HashMap;

use glam::{DVec3, Vec3, Vec3Swizzles};

/// The part of the sum of the sizes that a volume must be to count. Under it the parts of the
/// volume cancel, as those of a sheet with two sides do: what is left is rounding.
const VOLUME: f64 = 1.0e-9;

/// Whether every part of a mesh closes round a volume and looks out of it. A part is what
/// hangs together by the edges of its triangles.
///
/// It is so when each edge of a triangle belongs to exactly one other, which goes along it
/// the other way, and when the volume in each part, counted by the way its triangles are
/// wound, is above zero. The corners of two triangles are the same when they are the same
/// vertex, so vertices at the same place have to be joined before.
///
/// So these are not closed: a mesh that lacks a triangle, one with a triangle wound the
/// other way, one with a gap between two corners, however small, one with an edge at which
/// three triangles meet, and one with a part that looks inward.
pub(crate) fn is_closed(vertices: &[Vec3], triangles: &[[u32; 3]]) -> bool {
    let Some(across) = across_the_edges(triangles) else {
        return false;
    };
    let mut is_seen = vec![false; triangles.len()];
    for first in 0..triangles.len() {
        if !is_seen[first] && !looks_outward(vertices, triangles, &across, &mut is_seen, first) {
            return false;
        }
    }
    !triangles.is_empty()
}

/// For each triangle the triangles across its three edges. `None` when an edge has none, or
/// more than one, or one that goes along it the same way.
fn across_the_edges(triangles: &[[u32; 3]]) -> Option<Vec<[usize; 3]>> {
    let edges = |[a, b, c]: [u32; 3]| [(a, b), (b, c), (c, a)];
    let mut owner = HashMap::with_capacity(triangles.len() * 3);
    for (number, triangle) in triangles.iter().enumerate() {
        for edge in edges(*triangle) {
            if owner.insert(edge, number).is_some() {
                return None;
            }
        }
    }
    let other = |(from, to): (u32, u32)| owner.get(&(to, from)).copied();
    let across = triangles.iter().map(|triangle| {
        let [first, second, third] = edges(*triangle).map(other);
        Some([first?, second?, third?])
    });
    across.collect()
}

/// Whether the part of the mesh that the triangle `first` belongs to has a volume above zero.
/// Marks the triangles of the part as seen.
fn looks_outward(
    vertices: &[Vec3],
    triangles: &[[u32; 3]],
    across: &[[usize; 3]],
    is_seen: &mut [bool],
    first: usize,
) -> bool {
    let corners = |number: usize| triangles[number].map(|at| vertices[at as usize].as_dvec3());
    // From a corner of the part itself, so that a mesh far from its origin loses nothing.
    let [from, _, _] = corners(first);
    let (mut volume, mut size) = (0.0, 0.0);
    let mut open = vec![first];
    is_seen[first] = true;
    while let Some(number) = open.pop() {
        let [a, b, c]: [DVec3; 3] = corners(number).map(|corner| corner - from);
        let part = a.dot(b.cross(c));
        volume += part;
        size += a.abs().dot(sizes(b.abs(), c.abs()));
        for next in across[number] {
            if !is_seen[next] {
                is_seen[next] = true;
                open.push(next);
            }
        }
    }
    volume > size * VOLUME
}

/// The cross product with a sum in the place of each difference: how large the numbers are
/// that cancel in it, for two vectors without a number below zero.
fn sizes(one: DVec3, other: DVec3) -> DVec3 {
    one.yzx() * other.zxy() + one.zxy() * other.yzx()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of 2 by 4 by 6 m about a place, every triangle looking outward.
    fn block(at: Vec3) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let corner = |n: u32| {
            let side = |bit: u32| if n & bit == 0 { -1.0 } else { 1.0 };
            at + Vec3::new(side(1), side(2) * 2.0, side(4) * 3.0)
        };
        let faces = [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ];
        let halves = |[a, b, c, d]: [u32; 4]| [[a, b, c], [a, c, d]];
        let triangles = faces.into_iter().flat_map(halves).collect();
        ((0..8).map(corner).collect(), triangles)
    }

    /// Two meshes as one, with nothing joined.
    fn both(
        (mut vertices, mut triangles): (Vec<Vec3>, Vec<[u32; 3]>),
        (more, others): (Vec<Vec3>, Vec<[u32; 3]>),
    ) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let count = vertices.len() as u32;
        vertices.extend(more);
        triangles.extend(others.iter().map(|other| other.map(|at| at + count)));
        (vertices, triangles)
    }

    fn turned((vertices, triangles): (Vec<Vec3>, Vec<[u32; 3]>)) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let triangles = triangles.into_iter().map(|[a, b, c]| [a, c, b]);
        (vertices, triangles.collect())
    }

    #[test]
    fn req_phys_049_a_block_is_closed_near_and_far() {
        for at in [Vec3::ZERO, Vec3::new(4000.0, 0.0, -4000.0)] {
            let (vertices, triangles) = block(at);
            assert!(is_closed(&vertices, &triangles), "at {at}");
        }
        let (vertices, triangles) = both(block(Vec3::ZERO), block(Vec3::X * 9.0));
        assert!(is_closed(&vertices, &triangles), "two blocks");
    }

    #[test]
    fn req_phys_049_a_mesh_that_is_nearly_closed_is_open() {
        let (vertices, triangles) = block(Vec3::ZERO);
        for number in 0..triangles.len() {
            let mut lacking = triangles.clone();
            lacking.remove(number);
            assert!(!is_closed(&vertices, &lacking), "without {number}");
            let mut wound = triangles.clone();
            wound[number].swap(1, 2);
            assert!(!is_closed(&vertices, &wound), "{number} the other way");
        }
        // One triangle has a corner of its own, a hundredth of a millimetre away.
        let (mut apart, mut triangles) = (vertices.clone(), triangles);
        apart.push(vertices[triangles[0][0] as usize] + Vec3::X * 1.0e-5);
        triangles[0][0] = 8;
        assert!(!is_closed(&apart, &triangles), "a gap");
        assert!(!is_closed(&vertices, &[]), "no triangle");
    }

    #[test]
    fn req_phys_049_a_mesh_with_a_part_that_looks_inward_is_open() {
        let (vertices, triangles) = turned(block(Vec3::ZERO));
        assert!(!is_closed(&vertices, &triangles), "alone");
        for (one, other) in [
            (block(Vec3::ZERO), turned(block(Vec3::X * 9.0))),
            (turned(block(Vec3::X * 9.0)), block(Vec3::ZERO)),
        ] {
            let (vertices, triangles) = both(one, other);
            assert!(!is_closed(&vertices, &triangles), "beside another");
        }
    }

    #[test]
    fn req_phys_049_a_sheet_with_two_sides_is_open() {
        let vertices = [Vec3::ZERO, Vec3::X, Vec3::new(1.0, 0.3, 1.0), Vec3::Z].to_vec();
        let triangles = [[0, 1, 2], [0, 2, 3], [0, 2, 1], [0, 3, 2]];
        assert!(!is_closed(&vertices, &triangles));
    }

    /// Four corners of one plane, given exactly, with its two sides split along opposite
    /// diagonals. The rounding of the volume must not count, whichever corner a triangle
    /// begins with.
    #[test]
    fn req_phys_049_an_exactly_flat_sheet_is_open() {
        let corner = |x: f32, y: f32| Vec3::new(x, y, -x - y) / 1_048_576.0;
        let (wide, high) = (2_319_786.0, 1_545_871.0);
        let vertices = [(0.0, 0.0), (wide, 0.0), (wide, high), (0.0, high)];
        let vertices = vertices.map(|(x, y)| corner(x, y));
        for last in [[2, 1, 3], [1, 3, 2], [3, 2, 1]] {
            let triangles = [[0, 1, 2], [0, 2, 3], [0, 3, 1], last];
            assert!(!is_closed(&vertices, &triangles), "with {last:?}");
        }
    }

    #[test]
    fn req_phys_049_a_very_thin_plate_is_closed() {
        let (mut vertices, triangles) = block(Vec3::ZERO);
        for vertex in &mut vertices {
            vertex.y *= 2.5e-6;
        }
        assert!(is_closed(&vertices, &triangles), "ten micrometres");
    }
}
