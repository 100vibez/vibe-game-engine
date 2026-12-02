//! Round primitive meshes, built by spinning an outline around the Y axis.

use std::f32::consts::{FRAC_PI_2, TAU};

use crate::mesh::{MeshData, PrimitiveType};
use crate::vertex::Vertex;

/// Segments around the Y axis for cylinders and capsules.
const SEGMENTS: u32 = 32;
/// Rings in each half sphere of a capsule.
const CAP_RINGS: u32 = 8;

/// A point of the outline, from the top of the shape to the bottom.
struct OutlinePoint {
    radius: f32,
    y: f32,
    /// Outward and upward parts of the normal.
    normal: [f32; 2],
}

impl MeshData {
    /// Creates the mesh for a primitive type.
    #[must_use]
    pub fn from_primitive(primitive: &PrimitiveType) -> Self {
        match *primitive {
            PrimitiveType::Cube => Self::cube(),
            PrimitiveType::Plane => Self::plane(),
            PrimitiveType::Sphere { subdivisions } => {
                let rings = subdivisions.max(4);
                Self::sphere(rings * 2, rings)
            }
            PrimitiveType::Capsule { radius, height } => Self::capsule(radius, height),
            PrimitiveType::Cylinder { radius, height } => Self::cylinder(radius, height),
        }
    }

    /// Creates a closed cylinder centred at the origin, standing along Y.
    #[must_use]
    pub fn cylinder(radius: f32, height: f32) -> Self {
        let half = height * 0.5;
        let point = |radius, y, normal| OutlinePoint { radius, y, normal };
        revolve(&[
            point(0.0, half, [0.0, 1.0]),
            point(radius, half, [0.0, 1.0]),
            point(radius, half, [1.0, 0.0]),
            point(radius, -half, [1.0, 0.0]),
            point(radius, -half, [0.0, -1.0]),
            point(0.0, -half, [0.0, -1.0]),
        ])
    }

    /// Creates a capsule centred at the origin, standing along Y.
    ///
    /// `height` is the length of the straight part, so the capsule is
    /// `height + 2 * radius` tall.
    #[must_use]
    pub fn capsule(radius: f32, height: f32) -> Self {
        let cap = |center: f32, from: f32| {
            (0..=CAP_RINGS).map(move |ring| {
                let angle = from - FRAC_PI_2 * ring as f32 / CAP_RINGS as f32;
                let (sin, cos) = angle.sin_cos();
                OutlinePoint {
                    radius: radius * cos.max(0.0),
                    y: center + radius * sin,
                    normal: [cos, sin],
                }
            })
        };
        let outline: Vec<_> = cap(height * 0.5, FRAC_PI_2)
            .chain(cap(-height * 0.5, 0.0))
            .collect();
        revolve(&outline)
    }
}

/// Spins an outline around the Y axis into a mesh.
fn revolve(outline: &[OutlinePoint]) -> MeshData {
    let mut vertices = Vec::new();
    for (row, point) in outline.iter().enumerate() {
        for segment in 0..=SEGMENTS {
            let u = segment as f32 / SEGMENTS as f32;
            let (sin, cos) = (u * TAU).sin_cos();
            vertices.push(Vertex {
                position: [point.radius * cos, point.y, point.radius * sin],
                normal: [
                    point.normal[0] * cos,
                    point.normal[1],
                    point.normal[0] * sin,
                ],
                uv: [u, row as f32 / (outline.len() - 1) as f32],
                // The bitangent points to the top of the image, against V.
                tangent: [-sin, 0.0, cos, -1.0],
            });
        }
    }

    let row_length = SEGMENTS + 1;
    let mut indices = Vec::new();
    for row in 0..outline.len() as u32 - 1 {
        for segment in 0..SEGMENTS {
            let current = row * row_length + segment;
            let next = current + row_length;
            indices.extend([current, current + 1, next, current + 1, next + 1, next]);
        }
    }
    MeshData { vertices, indices }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// Checks that no triangle faces against its vertex normals.
    fn assert_faces_outward(mesh: &MeshData) {
        for triangle in mesh.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| &mesh.vertices[triangle[i] as usize]);
            let [pa, pb, pc] = [a, b, c].map(|v| Vec3::from(v.position));
            let face = (pb - pa).cross(pc - pa);
            let normal = Vec3::from(a.normal) + Vec3::from(b.normal) + Vec3::from(c.normal);
            assert!(
                face.dot(normal) >= -1e-6,
                "triangle {triangle:?} is inside out"
            );
        }
    }

    #[test]
    fn round_shapes_face_outward() {
        assert_faces_outward(&MeshData::cylinder(0.5, 2.0));
        assert_faces_outward(&MeshData::capsule(0.5, 2.0));
        assert_faces_outward(&MeshData::sphere(16, 12));
    }

    // REQ-RND-004
    #[test]
    fn tangents_match_the_texture_coordinates() {
        let meshes = [
            ("cube", MeshData::cube()),
            ("plane", MeshData::plane()),
            ("sphere", MeshData::sphere(32, 16)),
            ("cylinder", MeshData::cylinder(0.5, 2.0)),
            ("capsule", MeshData::capsule(0.5, 2.0)),
        ];
        for (name, mesh) in meshes {
            for triangle in mesh.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| &mesh.vertices[triangle[i] as usize]);
                let [pa, pb, pc] = [a, b, c].map(|v| Vec3::from(v.position));
                let [ta, tb, tc] = [a, b, c].map(|v| glam::Vec2::from(v.uv));
                let (e1, e2, t1, t2) = (pb - pa, pc - pa, tb - ta, tc - ta);
                let area = t1.x * t2.y - t2.x * t1.y;
                // Triangles at the poles have no size, or no texture area.
                if area.abs() < 1e-8 || e1.cross(e2).length() < 1e-8 {
                    continue;
                }
                let along_u = (e1 * t2.y - e2 * t1.y) / area;
                let along_v = (e2 * t1.x - e1 * t2.x) / area;
                let tangent = Vec3::new(b.tangent[0], b.tangent[1], b.tangent[2]);
                let bitangent = Vec3::from(b.normal).cross(tangent) * b.tangent[3];
                assert!(tangent.dot(along_u) > 0.0, "{name}: tangent is not along U");
                // As in glTF, the bitangent points to the top of the image.
                assert!(
                    bitangent.dot(along_v) < 0.0,
                    "{name}: bitangent points down the image"
                );
            }
        }
    }

    #[test]
    fn capsule_height_excludes_the_caps() {
        let mesh = MeshData::capsule(0.5, 2.0);
        let top = mesh
            .vertices
            .iter()
            .map(|v| v.position[1])
            .fold(0.0, f32::max);
        assert!((top - 1.5).abs() < 1e-5);
    }
}
