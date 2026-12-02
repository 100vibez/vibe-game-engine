use crate::vertex::Vertex;
use bevy_ecs::prelude::*;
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
    /// Bitangent is aligned with +Z direction (UV.y direction).
    #[must_use]
    pub fn plane() -> Self {
        // For a plane with normal +Y, tangent should be +X (aligned with UV.x)
        // Bitangent = cross(normal, tangent) * handedness = cross(+Y, +X) * 1 = -Z
        // But UV.y increases toward +Z, so we use handedness -1 to flip bitangent
        let tangent = [1.0, 0.0, 0.0, -1.0];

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
                    [1.0, 0.0, 0.0, 1.0]
                } else {
                    // Normalized tangent (already unit length since sin^2 + cos^2 = 1)
                    [tangent_x, 0.0, tangent_z, 1.0]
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
}

impl GpuMesh {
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

        let index_buffer = Arc::new(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Index Buffer"),
                contents: bytemuck::cast_slice(&data.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
        );

        Self {
            vertex_buffer,
            index_buffer,
            num_indices: data.indices.len() as u32,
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
