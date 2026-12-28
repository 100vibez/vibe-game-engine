use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

/// Vertex structure for PBR rendering with normal mapping support.
///
/// The tangent vector is stored as a vec4 where:
/// - xyz = tangent direction (perpendicular to normal, aligned with UV.x)
/// - w = handedness (+1 or -1) for bitangent calculation
///
/// The bitangent is calculated in the shader as: bitangent = cross(normal, tangent.xyz) * tangent.w
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, Serialize, Deserialize)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Tangent vector for normal mapping: xyz = tangent direction, w = handedness (+1 or -1)
    pub tangent: [f32; 4],
}

impl Vertex {
    #[must_use]
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // Position (location 0)
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // Normal (location 1)
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // UV (location 2)
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 3]>() * 2) as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Tangent (location 3)
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 3]>() * 2 + std::mem::size_of::<[f32; 2]>())
                        as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }

    /// The buffers of a vertex for the shaders that read every map of a material: the vertex,
    /// and in a buffer of its own the second texture coordinate (location 4), at which a map
    /// is read that does not lie as the base colour does (REQ-ASSET-044).
    ///
    /// A mesh without second coordinates has no such buffer. Any buffer with eight bytes for
    /// each vertex stands in for it then, as no map reads the coordinate: the passes bind the
    /// vertex buffer itself.
    #[must_use]
    pub fn with_second_coordinates() -> [Option<wgpu::VertexBufferLayout<'static>>; 2] {
        let second = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                offset: 0,
                shader_location: 4,
                format: wgpu::VertexFormat::Float32x2,
            }],
        };
        [Some(Self::desc()), Some(second)]
    }
}
