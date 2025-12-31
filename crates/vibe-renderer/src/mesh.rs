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

        // Front face (+Z)
        vertices.push(Vertex {
            position: positions[4],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[5],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[6],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
        });
        vertices.push(Vertex {
            position: positions[7],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
        });

        // Back face (-Z)
        vertices.push(Vertex {
            position: positions[1],
            normal: [0.0, 0.0, -1.0],
            uv: [0.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[0],
            normal: [0.0, 0.0, -1.0],
            uv: [1.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[3],
            normal: [0.0, 0.0, -1.0],
            uv: [1.0, 0.0],
        });
        vertices.push(Vertex {
            position: positions[2],
            normal: [0.0, 0.0, -1.0],
            uv: [0.0, 0.0],
        });

        // Right face (+X)
        vertices.push(Vertex {
            position: positions[5],
            normal: [1.0, 0.0, 0.0],
            uv: [0.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[1],
            normal: [1.0, 0.0, 0.0],
            uv: [1.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[2],
            normal: [1.0, 0.0, 0.0],
            uv: [1.0, 0.0],
        });
        vertices.push(Vertex {
            position: positions[6],
            normal: [1.0, 0.0, 0.0],
            uv: [0.0, 0.0],
        });

        // Left face (-X)
        vertices.push(Vertex {
            position: positions[0],
            normal: [-1.0, 0.0, 0.0],
            uv: [0.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[4],
            normal: [-1.0, 0.0, 0.0],
            uv: [1.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[7],
            normal: [-1.0, 0.0, 0.0],
            uv: [1.0, 0.0],
        });
        vertices.push(Vertex {
            position: positions[3],
            normal: [-1.0, 0.0, 0.0],
            uv: [0.0, 0.0],
        });

        // Top face (+Y)
        vertices.push(Vertex {
            position: positions[7],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[6],
            normal: [0.0, 1.0, 0.0],
            uv: [1.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[2],
            normal: [0.0, 1.0, 0.0],
            uv: [1.0, 0.0],
        });
        vertices.push(Vertex {
            position: positions[3],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0, 0.0],
        });

        // Bottom face (-Y)
        vertices.push(Vertex {
            position: positions[0],
            normal: [0.0, -1.0, 0.0],
            uv: [0.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[1],
            normal: [0.0, -1.0, 0.0],
            uv: [1.0, 1.0],
        });
        vertices.push(Vertex {
            position: positions[5],
            normal: [0.0, -1.0, 0.0],
            uv: [1.0, 0.0],
        });
        vertices.push(Vertex {
            position: positions[4],
            normal: [0.0, -1.0, 0.0],
            uv: [0.0, 0.0],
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
    pub fn plane() -> Self {
        let vertices = vec![
            Vertex {
                position: [-0.5, 0.0, -0.5],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0, 0.0],
            },
            Vertex {
                position: [0.5, 0.0, -0.5],
                normal: [0.0, 1.0, 0.0],
                uv: [1.0, 0.0],
            },
            Vertex {
                position: [0.5, 0.0, 0.5],
                normal: [0.0, 1.0, 0.0],
                uv: [1.0, 1.0],
            },
            Vertex {
                position: [-0.5, 0.0, 0.5],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0, 1.0],
            },
        ];

        // Two triangles forming a quad
        let indices = vec![
            0, 1, 2, // First triangle
            0, 2, 3, // Second triangle
        ];

        Self { vertices, indices }
    }
}

/// GPU-side mesh with vertex and index buffers
pub struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub num_indices: u32,
}

impl GpuMesh {
    pub fn from_mesh_data(device: &wgpu::Device, data: &MeshData) -> Self {
        use wgpu::util::DeviceExt;

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Vertex Buffer"),
            contents: bytemuck::cast_slice(&data.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Index Buffer"),
            contents: bytemuck::cast_slice(&data.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        Self {
            vertex_buffer,
            index_buffer,
            num_indices: data.indices.len() as u32,
        }
    }
}

/// Primitive mesh types that can be generated procedurally
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum PrimitiveType {
    Cube,
    Plane,
    Sphere { subdivisions: u32 },
    Capsule { radius: f32, height: f32 },
    Cylinder { radius: f32, height: f32 },
}

impl Default for PrimitiveType {
    fn default() -> Self {
        Self::Cube
    }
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
pub struct Mesh {
    /// Source of the mesh data
    pub source: MeshSource,
    /// Runtime GPU mesh ID (not serialized, set during loading)
    #[serde(skip)]
    pub gpu_mesh_id: Option<usize>,
}

impl Default for Mesh {
    fn default() -> Self {
        Self {
            source: MeshSource::default(),
            gpu_mesh_id: None,
        }
    }
}

impl Mesh {
    /// Create a mesh from a primitive type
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
    pub fn cube() -> Self {
        Self::primitive(PrimitiveType::Cube)
    }

    /// Create a plane mesh
    pub fn plane() -> Self {
        Self::primitive(PrimitiveType::Plane)
    }
}
