//! The triangles of a built-in shape are divided when its scale makes them long
//! (REQ-RND-120, ADR-0198).
//!
//! A graphics card finds what a vertex gives to a pixel, as a place on the surface or a
//! texture coordinate, with an error that grows with the size of the triangle. On a cube of
//! two kilometres that error is a part of a pixel, and what is drawn on the cube moves when
//! the camera turns. Triangles of at most [`LONGEST_EDGE`] keep it far under a pixel.

use glam::{Mat4, Vec2, Vec3, Vec4, Vec4Swizzles};
use vibe_renderer::vertex::Vertex;
use vibe_renderer::MeshData;

/// The longest edge that a triangle of a built-in shape may have in the world, in metres.
/// On an RTX 2080 SUPER the pattern of a floor stays still at 3840 × 2160 with edges of
/// 424 m, and not with 707 m.
pub(super) const LONGEST_EDGE: f32 = 128.0;

/// Into how many parts an edge is divided at most.
pub(super) const MOST_PARTS: u32 = 64;

/// How many triangles a divided shape has at most.
const MOST_TRIANGLES: usize = 1 << 18;

/// What of a shape decides into how many parts its triangles are divided.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::render) struct Edges {
    /// The longest reach of an edge of a triangle along each axis of the shape.
    longest: Vec3,
    triangles: usize,
}

impl Edges {
    /// The edges of the triangles of `mesh`.
    pub(in crate::render) fn of(mesh: &MeshData) -> Self {
        let mut longest = Vec3::ZERO;
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = corners(mesh, triangle).map(|v| Vec3::from_array(v.position));
            for edge in [b - a, c - b, a - c] {
                longest = longest.max(edge.abs());
            }
        }
        Self {
            longest,
            triangles: mesh.indices.len() / 3,
        }
    }

    /// Into how many parts each edge is divided so that with `transform` no edge is longer
    /// than [`LONGEST_EDGE`]: 1 leaves the shape as it is. The length is taken from the
    /// longest reach along each axis, which is never shorter than the longest edge.
    pub(in crate::render) fn parts(&self, transform: Mat4) -> u32 {
        let scale = Vec3::new(
            transform.x_axis.xyz().length(),
            transform.y_axis.xyz().length(),
            transform.z_axis.xyz().length(),
        );
        let length = (self.longest * scale).length();
        if !length.is_finite() || self.triangles == 0 {
            return 1;
        }
        let wanted = (length / LONGEST_EDGE).ceil().clamp(1.0, MOST_PARTS as f32) as u32;
        let room = ((MOST_TRIANGLES / self.triangles) as f32).sqrt().floor() as u32;
        wanted.min(room.max(1))
    }
}

/// `mesh` with each triangle divided into `parts` × `parts` triangles on the same surface.
/// Every position, normal, texture coordinate and tangent lies where the triangle had it.
/// Two triangles that share an edge get the same points on it, so no gap opens.
pub(super) fn divided(mesh: &MeshData, parts: u32) -> MeshData {
    if parts <= 1 {
        return mesh.clone();
    }
    let per_triangle = (parts as usize + 1) * (parts as usize + 2) / 2;
    let triangles = mesh.indices.len() / 3;
    let mut out = MeshData {
        vertices: Vec::with_capacity(triangles * per_triangle),
        indices: Vec::with_capacity(mesh.indices.len() * (parts * parts) as usize),
    };
    for triangle in mesh.indices.as_chunks::<3>().0 {
        divide(&mut out, corners(mesh, triangle), parts);
    }
    out
}

fn corners<'a>(mesh: &'a MeshData, triangle: &[u32; 3]) -> [&'a Vertex; 3] {
    triangle.map(|corner| &mesh.vertices[corner as usize])
}

/// Adds one triangle as `parts` rows of smaller ones. The point (i, j) is i steps from the
/// first corner towards the second and j steps towards the third.
fn divide(out: &mut MeshData, corners: [&Vertex; 3], parts: u32) {
    let first = out.vertices.len() as u32;
    // The index of the point (i, j): the rows before j hold parts + 1, parts, ... points.
    let at = |i: u32, j: u32| first + j * (parts + 1) - j * j.saturating_sub(1) / 2 + i;
    for j in 0..=parts {
        for i in 0..=parts - j {
            out.vertices.push(point(corners, [parts - i - j, i, j]));
        }
    }
    for j in 0..parts {
        for i in 0..parts - j {
            out.indices.extend([at(i, j), at(i + 1, j), at(i, j + 1)]);
            if i + j + 1 < parts {
                out.indices
                    .extend([at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
            }
        }
    }
}

/// The vertex with the weights `steps` of the three corners, of `steps` summed. A corner
/// with the weight 0 adds exactly nothing, and a sum of two does not depend on their order:
/// so a point on an edge is the same from both triangles that share the edge.
fn point(corners: [&Vertex; 3], steps: [u32; 3]) -> Vertex {
    let whole = (steps[0] + steps[1] + steps[2]) as f32;
    let weights = steps.map(|step| step as f32);
    let mix3 = |of: fn(&Vertex) -> Vec3| {
        let [a, b, c] = [0, 1, 2].map(|corner| of(corners[corner]) * weights[corner]);
        (a + b + c) / whole
    };
    let position = mix3(|v| Vec3::from_array(v.position));
    let normal = mix3(|v| Vec3::from_array(v.normal));
    let tangent = mix3(|v| Vec4::from_array(v.tangent).xyz());
    let [a, b, c] = [0, 1, 2].map(|corner| Vec2::from_array(corners[corner].uv) * weights[corner]);
    Vertex {
        position: position.to_array(),
        normal: normal.normalize_or_zero().to_array(),
        uv: ((a + b + c) / whole).to_array(),
        tangent: tangent
            .normalize_or_zero()
            .extend(corners[0].tangent[3])
            .to_array(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn area(mesh: &MeshData) -> f32 {
        let triangles = mesh.indices.as_chunks::<3>().0.iter();
        triangles
            .map(|t| {
                let [a, b, c] = corners(mesh, t).map(|v| Vec3::from_array(v.position));
                (b - a).cross(c - a).length() / 2.0
            })
            .sum()
    }

    /// How often each directed edge is drawn, by the bits of the positions of its ends.
    fn edges(mesh: &MeshData) -> HashMap<[[u32; 3]; 2], i32> {
        let mut edges = HashMap::new();
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let ends = corners(mesh, triangle).map(|v| v.position.map(f32::to_bits));
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                *edges.entry([ends[from], ends[to]]).or_default() += 1;
            }
        }
        edges
    }

    #[test]
    fn req_rnd_120_a_divided_shape_is_the_same_surface() {
        let cube = MeshData::cube();
        for parts in [2, 3, 23] {
            let fine = divided(&cube, parts);
            assert_eq!(
                fine.indices.len(),
                cube.indices.len() * (parts * parts) as usize
            );
            assert!((area(&fine) - 6.0).abs() < 1e-3, "{parts}: {}", area(&fine));
            for triangle in fine.indices.as_chunks::<3>().0 {
                is_on_its_face(corners(&fine, triangle));
            }
        }
    }

    /// The same side faces out, every vertex lies on a face of the cube and keeps the normal
    /// and the tangent of that face.
    fn is_on_its_face([a, b, c]: [&Vertex; 3]) {
        let [pa, pb, pc] = [a, b, c].map(|v| Vec3::from_array(v.position));
        let normal = Vec3::from_array(a.normal);
        assert!((pb - pa).cross(pc - pa).dot(normal) > 0.0);
        for vertex in [a, b, c] {
            assert_eq!(Vec3::from_array(vertex.position).dot(normal), 0.5);
            assert_eq!(vertex.normal, a.normal);
            assert_eq!(vertex.tangent, a.tangent);
            assert!(vertex.uv.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }

    #[test]
    fn req_rnd_120_texture_coordinates_stay_where_they_were_on_the_surface() {
        // On the face of the cube that looks along +Z, u grows with x and v falls with y.
        let cube = MeshData::cube();
        let front = |mesh: &MeshData| -> Vec<Vertex> {
            let all = mesh.vertices.iter();
            all.filter(|v| v.normal == [0.0, 0.0, 1.0])
                .copied()
                .collect()
        };
        let corners = front(&cube);
        let u_of = |x: f32| {
            let (a, b) = (&corners[0], &corners[1]);
            a.uv[0] + (x - a.position[0]) / (b.position[0] - a.position[0]) * (b.uv[0] - a.uv[0])
        };
        for vertex in front(&divided(&cube, 7)) {
            assert!(
                (vertex.uv[0] - u_of(vertex.position[0])).abs() < 1e-6,
                "{vertex:?}"
            );
        }
    }

    #[test]
    fn req_rnd_120_no_gap_opens_between_divided_triangles() {
        // Every edge is drawn once in each direction, with the same bits at its ends: inside
        // a face, and where two faces of the cube meet, though each face has vertices of
        // its own.
        for parts in [1, 2, 5, 23] {
            let fine = divided(&MeshData::cube(), parts);
            let edges = edges(&fine);
            assert_eq!(edges.len(), fine.indices.len(), "{parts}");
            for (edge, times) in &edges {
                assert_eq!(*times, 1, "{parts}");
                assert!(edges.contains_key(&[edge[1], edge[0]]), "{parts}: {edge:?}");
            }
        }
        // The points on an edge of the cube are the same from both faces.
        let fine = divided(&MeshData::cube(), 23);
        let on_edge = |normal: [f32; 3]| -> Vec<[u32; 3]> {
            let of_face = fine.vertices.iter().filter(|v| v.normal == normal);
            let mut points: Vec<_> = of_face
                .filter(|v| v.position[1] == 0.5 && v.position[2] == 0.5)
                .map(|v| v.position.map(f32::to_bits))
                .collect();
            points.sort_unstable();
            points.dedup();
            points
        };
        assert_eq!(on_edge([0.0, 1.0, 0.0]).len(), 24);
        assert_eq!(on_edge([0.0, 1.0, 0.0]), on_edge([0.0, 0.0, 1.0]));
    }

    #[test]
    fn req_rnd_120_the_parts_follow_the_scale() {
        let cube = Edges::of(&MeshData::cube());
        let scaled = |x, y, z| cube.parts(Mat4::from_scale(Vec3::new(x, y, z)));
        assert_eq!(scaled(1.0, 1.0, 1.0), 1);
        assert_eq!(scaled(90.0, 0.1, 90.0), 1);
        assert_eq!(scaled(91.0, 0.1, 91.0), 2);
        // The floor of a new scene: its diagonal of 2828 m in pieces of at most 128 m.
        assert_eq!(scaled(2000.0, 0.1, 2000.0), 23);
        assert!(2000.0 * 2.0_f32.sqrt() / 23.0 <= LONGEST_EDGE);
        assert_eq!(scaled(1.0e6, 1.0, 1.0e6), MOST_PARTS);
        assert_eq!(scaled(f32::NAN, 1.0, 1.0), 1);
        assert_eq!(scaled(f32::INFINITY, 1.0, 1.0), 1);
        // Turning a shape does not divide it.
        let turned = Mat4::from_rotation_y(0.7) * Mat4::from_scale(Vec3::splat(90.0 * 0.8));
        assert_eq!(cube.parts(turned), 1);
        // A shape of many triangles is divided less, so that it stays under the limit.
        let sphere = Edges::of(&MeshData::sphere(64, 32));
        let parts = sphere.parts(Mat4::from_scale(Vec3::splat(1.0e6)));
        assert!(parts >= 2 && (parts * parts) as usize * sphere.triangles <= MOST_TRIANGLES);
    }
}
