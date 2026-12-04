use crate::gi::ProxyMesh;
use crate::objects::Bounds;
use crate::vertex::Vertex;
use bevy_ecs::prelude::*;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Mesh data containing vertices and indices
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    /// Create a cube mesh with size 1.0, centered at origin
    /// Uses 24 vertices (4 per face * 6 faces) for proper normals
    ///
    /// Tangent vectors are calculated to be perpendicular to the normal
    /// and aligned with the UV.x direction for each face.
    #[must_use]
    pub fn cube() -> Self {
        // Define positions for cube corners
        let positions = [
            [-0.5, -0.5, -0.5], // 0: left-bottom-back
            [0.5, -0.5, -0.5],  // 1: right-bottom-back
            [0.5, 0.5, -0.5],   // 2: right-top-back
            [-0.5, 0.5, -0.5],  // 3: left-top-back
            [-0.5, -0.5, 0.5],  // 4: left-bottom-front
            [0.5, -0.5, 0.5],   // 5: right-bottom-front
            [0.5, 0.5, 0.5],    // 6: right-top-front
            [-0.5, 0.5, 0.5],   // 7: left-top-front
        ];

        let mut vertices = Vec::with_capacity(24);

        // Front face (+Z): normal = +Z, tangent = +X (UV.x increases to the right)
        let front_tangent = [1.0, 0.0, 0.0, 1.0];
        vertices.push(Vertex {
            position: positions[4],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
            tangent: front_tangent,
        });
        vertices.push(Vertex {
            position: positions[5],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
            tangent: front_tangent,
        });
        vertices.push(Vertex {
            position: positions[6],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
            tangent: front_tangent,
        });
        vertices.push(Vertex {
            position: positions[7],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            tangent: front_tangent,
        });

        // Back face (-Z): normal = -Z, tangent = -X (UV.x increases to the left when looking at back)
        let back_tangent = [-1.0, 0.0, 0.0, 1.0];
        vertices.push(Vertex {
            position: positions[1],
            normal: [0.0, 0.0, -1.0],
            uv: [0.0, 1.0],
            tangent: back_tangent,
        });
        vertices.push(Vertex {
            position: positions[0],
            normal: [0.0, 0.0, -1.0],
            uv: [1.0, 1.0],
            tangent: back_tangent,
        });
        vertices.push(Vertex {
            position: positions[3],
            normal: [0.0, 0.0, -1.0],
            uv: [1.0, 0.0],
            tangent: back_tangent,
        });
        vertices.push(Vertex {
            position: positions[2],
            normal: [0.0, 0.0, -1.0],
            uv: [0.0, 0.0],
            tangent: back_tangent,
        });

        // Right face (+X): normal = +X, tangent = -Z (UV.x increases toward -Z)
        let right_tangent = [0.0, 0.0, -1.0, 1.0];
        vertices.push(Vertex {
            position: positions[5],
            normal: [1.0, 0.0, 0.0],
            uv: [0.0, 1.0],
            tangent: right_tangent,
        });
        vertices.push(Vertex {
            position: positions[1],
            normal: [1.0, 0.0, 0.0],
            uv: [1.0, 1.0],
            tangent: right_tangent,
        });
        vertices.push(Vertex {
            position: positions[2],
            normal: [1.0, 0.0, 0.0],
            uv: [1.0, 0.0],
            tangent: right_tangent,
        });
        vertices.push(Vertex {
            position: positions[6],
            normal: [1.0, 0.0, 0.0],
            uv: [0.0, 0.0],
            tangent: right_tangent,
        });

        // Left face (-X): normal = -X, tangent = +Z (UV.x increases toward +Z)
        let left_tangent = [0.0, 0.0, 1.0, 1.0];
        vertices.push(Vertex {
            position: positions[0],
            normal: [-1.0, 0.0, 0.0],
            uv: [0.0, 1.0],
            tangent: left_tangent,
        });
        vertices.push(Vertex {
            position: positions[4],
            normal: [-1.0, 0.0, 0.0],
            uv: [1.0, 1.0],
            tangent: left_tangent,
        });
        vertices.push(Vertex {
            position: positions[7],
            normal: [-1.0, 0.0, 0.0],
            uv: [1.0, 0.0],
            tangent: left_tangent,
        });
        vertices.push(Vertex {
            position: positions[3],
            normal: [-1.0, 0.0, 0.0],
            uv: [0.0, 0.0],
            tangent: left_tangent,
        });

        // Top face (+Y): normal = +Y, tangent = +X (UV.x increases to the right)
        let top_tangent = [1.0, 0.0, 0.0, 1.0];
        vertices.push(Vertex {
            position: positions[7],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0, 1.0],
            tangent: top_tangent,
        });
        vertices.push(Vertex {
            position: positions[6],
            normal: [0.0, 1.0, 0.0],
            uv: [1.0, 1.0],
            tangent: top_tangent,
        });
        vertices.push(Vertex {
            position: positions[2],
            normal: [0.0, 1.0, 0.0],
            uv: [1.0, 0.0],
            tangent: top_tangent,
        });
        vertices.push(Vertex {
            position: positions[3],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0, 0.0],
            tangent: top_tangent,
        });

        // Bottom face (-Y): normal = -Y, tangent = +X (UV.x increases to the right)
        let bottom_tangent = [1.0, 0.0, 0.0, 1.0];
        vertices.push(Vertex {
            position: positions[0],
            normal: [0.0, -1.0, 0.0],
            uv: [0.0, 1.0],
            tangent: bottom_tangent,
        });
        vertices.push(Vertex {
            position: positions[1],
            normal: [0.0, -1.0, 0.0],
            uv: [1.0, 1.0],
            tangent: bottom_tangent,
        });
        vertices.push(Vertex {
            position: positions[5],
            normal: [0.0, -1.0, 0.0],
            uv: [1.0, 0.0],
            tangent: bottom_tangent,
        });
        vertices.push(Vertex {
            position: positions[4],
            normal: [0.0, -1.0, 0.0],
            uv: [0.0, 0.0],
            tangent: bottom_tangent,
        });

        // Generate indices (6 faces * 2 triangles * 3 vertices = 36 indices)
        let mut indices = Vec::with_capacity(36);
        for face in 0..6 {
            let base = face * 4;
            // First triangle
            indices.push(base);
            indices.push(base + 1);
            indices.push(base + 2);
            // Second triangle
            indices.push(base);
            indices.push(base + 2);
            indices.push(base + 3);
        }

        Self { vertices, indices }
    }

    /// Create a plane mesh on XZ plane with size 1.0
    /// The plane is centered at the origin and lies on the XZ plane (Y=0)
    ///
    /// Tangent is aligned with +X direction (UV.x direction).
    /// Bitangent is aligned with -Z direction (the top of the image).
    #[must_use]
    pub fn plane() -> Self {
        // The bitangent, cross(normal, tangent) * w, points to the top of the
        // image as in glTF. UV.y grows towards +Z, so that is -Z.
        let tangent = [1.0, 0.0, 0.0, 1.0];

        let vertices = vec![
            Vertex {
                position: [-0.5, 0.0, -0.5],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0, 0.0],
                tangent,
            },
            Vertex {
                position: [0.5, 0.0, -0.5],
                normal: [0.0, 1.0, 0.0],
                uv: [1.0, 0.0],
                tangent,
            },
            Vertex {
                position: [0.5, 0.0, 0.5],
                normal: [0.0, 1.0, 0.0],
                uv: [1.0, 1.0],
                tangent,
            },
            Vertex {
                position: [-0.5, 0.0, 0.5],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0, 1.0],
                tangent,
            },
        ];

        // Two triangles forming a quad (CCW winding for upward-facing normal)
        let indices = vec![
            0, 2, 1, // First triangle
            0, 3, 2, // Second triangle
        ];

        Self { vertices, indices }
    }

    /// Create a UV sphere mesh with radius 0.5 (diameter 1.0), centered at origin
    ///
    /// # Arguments
    /// * `segments` - Number of horizontal segments (longitude)
    /// * `rings` - Number of vertical rings (latitude)
    ///
    /// Tangent vectors are calculated analytically for proper normal mapping.
    /// The tangent is aligned with the direction of increasing theta (longitude),
    /// which corresponds to the UV.x direction.
    #[must_use]
    pub fn sphere(segments: u32, rings: u32) -> Self {
        use std::f32::consts::PI;

        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        // Generate vertices
        for ring in 0..=rings {
            let phi = PI * ring as f32 / rings as f32; // 0 to PI (top to bottom)
            let y = 0.5 * phi.cos();
            let ring_radius = 0.5 * phi.sin();

            for segment in 0..=segments {
                let theta = 2.0 * PI * segment as f32 / segments as f32; // 0 to 2*PI
                let x = ring_radius * theta.cos();
                let z = ring_radius * theta.sin();

                // Normal points outward from center
                // Normalize by multiplying by 2 (since radius is 0.5)
                let normal = [x * 2.0, y * 2.0, z * 2.0];

                // UV coordinates
                let u = segment as f32 / segments as f32;
                let v = ring as f32 / rings as f32;

                // Tangent is the derivative of position with respect to theta (longitude)
                // d(position)/d(theta) = ring_radius * (-sin(theta), 0, cos(theta))
                // This points in the direction of increasing U (which maps to increasing theta)
                // We normalize this vector
                let tangent_x = -theta.sin();
                let tangent_z = theta.cos();
                // At the poles (ring_radius near 0), we need a fallback tangent
                // Use +X direction as fallback, which is consistent with the equator at theta=0
                let tangent = if ring_radius.abs() < 0.0001 {
                    // At poles, use a consistent tangent
                    [1.0, 0.0, 0.0, -1.0]
                } else {
                    // Normalized tangent (already unit length since sin^2 + cos^2 = 1)
                    [tangent_x, 0.0, tangent_z, -1.0]
                };

                vertices.push(Vertex {
                    position: [x, y, z],
                    normal,
                    uv: [u, v],
                    tangent,
                });
            }
        }

        // Generate indices with CCW winding (for front-face when viewed from outside)
        let verts_per_ring = segments + 1;
        for ring in 0..rings {
            for segment in 0..segments {
                let current = ring * verts_per_ring + segment;
                let next = current + verts_per_ring;

                // Two triangles per quad - CCW winding order
                indices.push(current);
                indices.push(current + 1);
                indices.push(next);

                indices.push(current + 1);
                indices.push(next + 1);
                indices.push(next);
            }
        }

        Self { vertices, indices }
    }

    /// Create a sphere with default subdivisions (16 segments, 12 rings)
    #[must_use]
    pub fn sphere_default() -> Self {
        Self::sphere(16, 12)
    }
}

/// GPU-side mesh with vertex and index buffers.
///
/// Buffers are wrapped in `Arc` to allow efficient sharing with draw calls
/// without copying the underlying GPU buffers.
#[derive(Clone)]
pub struct GpuMesh {
    pub vertex_buffer: std::sync::Arc<wgpu::Buffer>,
    pub index_buffer: std::sync::Arc<wgpu::Buffer>,
    pub num_indices: u32,
    /// A coarse copy for rays.
    pub proxy: std::sync::Arc<ProxyMesh>,
    /// The mesh in pieces that can be left out when they are not visible.
    pub chunks: std::sync::Arc<[MeshChunk]>,
}

/// Triangles of a mesh that are close to each other.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshChunk {
    pub indices: std::ops::Range<u32>,
    pub bounds: Bounds,
}

/// Triangles that a chunk has at most.
const CHUNK_TRIANGLES: usize = 16 * 1024;

/// Splits a mesh into chunks, and sorts its triangles by them.
fn split_into_chunks(vertices: &[Vertex], indices: &mut [u32]) -> Vec<MeshChunk> {
    let position = |index: u32| Vec3::from(vertices[index as usize].position);
    let mut chunks = Vec::new();
    let (triangles, _) = indices.as_chunks_mut::<3>();
    // Parts of the mesh that may still be too large.
    let mut open = Vec::new();
    open.push(0..triangles.len());
    while let Some(range) = open.pop() {
        let part = &mut triangles[range.clone()];
        if part.len() <= CHUNK_TRIANGLES {
            let corners = part.iter().flatten().map(|index| position(*index));
            chunks.push(MeshChunk {
                indices: range.start as u32 * 3..range.end as u32 * 3,
                bounds: Bounds::around(corners),
            });
            continue;
        }
        // Half of the triangles on each side, along the longest direction.
        let middle = |t: &[u32; 3]| t.iter().map(|index| position(*index)).sum::<Vec3>();
        let min = part
            .iter()
            .map(middle)
            .reduce(Vec3::min)
            .unwrap_or_default();
        let max = part
            .iter()
            .map(middle)
            .reduce(Vec3::max)
            .unwrap_or_default();
        let axis = (max - min).max_position();
        let half = part.len() / 2;
        part.select_nth_unstable_by(half, |a, b| middle(a)[axis].total_cmp(&middle(b)[axis]));
        open.push(range.start + half..range.end);
        open.push(range.start..range.start + half);
    }
    chunks
}

impl GpuMesh {
    /// Distance from the origin of the mesh to its farthest part.
    #[must_use]
    pub fn radius(&self) -> f32 {
        let reach = |chunk: &MeshChunk| chunk.bounds.center.length() + chunk.bounds.radius;
        self.chunks.iter().map(reach).fold(0.0, f32::max)
    }

    #[must_use]
    pub fn from_mesh_data(device: &wgpu::Device, data: &MeshData) -> Self {
        use std::sync::Arc;
        use wgpu::util::DeviceExt;

        let vertex_buffer = Arc::new(device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("Vertex Buffer"),
                contents: bytemuck::cast_slice(&data.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            },
        ));

        let mut indices = data.indices.clone();
        let chunks = split_into_chunks(&data.vertices, &mut indices);
        let index_buffer = Arc::new(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Index Buffer"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
        );

        Self {
            vertex_buffer,
            index_buffer,
            num_indices: data.indices.len() as u32,
            proxy: Arc::new(ProxyMesh::new(&data.vertices, &data.indices)),
            chunks: chunks.into(),
        }
    }
}

/// Primitive mesh types that can be generated procedurally
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub enum PrimitiveType {
    #[default]
    Cube,
    Plane,
    Sphere {
        subdivisions: u32,
    },
    /// A cylinder with round caps. `height` is the length between the caps.
    Capsule {
        radius: f32,
        height: f32,
    },
    Cylinder {
        radius: f32,
        height: f32,
    },
}

/// Source of mesh data - either a primitive or an asset path
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum MeshSource {
    /// Procedurally generated primitive
    Primitive(PrimitiveType),
    /// Reference to an asset file (e.g., "models/hero.glb")
    Asset(String),
}

impl Default for MeshSource {
    fn default() -> Self {
        Self::Primitive(PrimitiveType::Cube)
    }
}

/// Mesh component that references mesh data
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
#[derive(Default)]
pub struct Mesh {
    /// Source of the mesh data
    pub source: MeshSource,
    /// Runtime GPU mesh ID (not serialized, set during loading)
    #[serde(skip)]
    pub gpu_mesh_id: Option<usize>,
}

impl Mesh {
    /// Create a mesh from a primitive type
    #[must_use]
    pub fn primitive(primitive: PrimitiveType) -> Self {
        Self {
            source: MeshSource::Primitive(primitive),
            gpu_mesh_id: None,
        }
    }

    /// Create a mesh from an asset path
    pub fn asset(path: impl Into<String>) -> Self {
        Self {
            source: MeshSource::Asset(path.into()),
            gpu_mesh_id: None,
        }
    }

    /// Create a cube mesh
    #[must_use]
    pub fn cube() -> Self {
        Self::primitive(PrimitiveType::Cube)
    }

    /// Create a plane mesh
    #[must_use]
    pub fn plane() -> Self {
        Self::primitive(PrimitiveType::Plane)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_meshes_are_split_into_compact_chunks() {
        // A flat grid with more triangles than fit into one chunk.
        let side = 200_u32;
        let vertices: Vec<_> = (0..side * side)
            .map(|i| Vertex {
                position: [(i % side) as f32, 0.0, (i / side) as f32],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .collect();
        let mut indices: Vec<u32> = (0..side * side)
            .filter(|i| i % side < side - 1 && i / side < side - 1)
            .flat_map(|i| [i, i + side, i + 1, i + 1, i + side, i + side + 1])
            .collect();
        let sorted = |indices: &[u32]| {
            let mut triangles = indices.as_chunks::<3>().0.to_vec();
            triangles.sort_unstable();
            triangles
        };
        let before = sorted(&indices);
        let chunks = split_into_chunks(&vertices, &mut indices);
        assert_eq!(sorted(&indices), before, "triangles got lost or changed");

        assert!(chunks.len() >= 5, "there are {} chunks", chunks.len());
        let mut next = 0;
        for chunk in &chunks {
            assert_eq!(chunk.indices.start, next, "the chunks have gaps");
            next = chunk.indices.end;
            assert!(chunk.indices.len() <= CHUNK_TRIANGLES * 3);
            assert!(
                chunk.bounds.radius < 100.0,
                "{:?} is too large",
                chunk.bounds
            );
        }
        assert_eq!(next as usize, indices.len());
    }
}
