//! A mesh on the GPU.

use std::sync::Arc;

use wgpu::util::BufferInitDescriptor;

use super::{split_into_chunks, GpuMesh, MeshChunk, MeshData, ProxyMesh};
use crate::work::CountedDevice as _;

/// The second texture coordinate of the vertices of a mesh, for the maps of its material that
/// do not lie on it as the base colour does (REQ-ASSET-044).
#[derive(Clone)]
pub struct SecondCoordinates {
    /// Two floats for each vertex, in the order of the vertex buffer.
    pub buffer: Arc<wgpu::Buffer>,
    /// The maps that read it: the `SECOND_` bits of [`TextureFlags`](crate::material::TextureFlags).
    pub maps: u32,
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
        let ray_usage = crate::rays::raster_mesh_usage(device);
        let vertex_buffer = Arc::new(device.make_buffer_init(&BufferInitDescriptor {
            label: Some("Vertex Buffer"),
            contents: bytemuck::cast_slice(&data.vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | ray_usage,
        }));

        let mut indices = data.indices.clone();
        let chunks = split_into_chunks(&data.vertices, &mut indices);
        let index_buffer = Arc::new(device.make_buffer_init(&BufferInitDescriptor {
            label: Some("Index Buffer"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::STORAGE | ray_usage,
        }));

        Self {
            vertex_buffer,
            index_buffer,
            num_indices: data.indices.len() as u32,
            proxy: Arc::new(ProxyMesh::new(&data.vertices, &data.indices)),
            chunks: chunks.into(),
            second_coordinates: None,
            seen: true,
            cast_shadows: true,
        }
    }
}

impl GpuMesh {
    /// The mesh with a second texture coordinate for each vertex, in the order of the
    /// vertices, which the `maps` read: the `SECOND_` bits of
    /// [`TextureFlags`](crate::material::TextureFlags).
    #[must_use]
    pub fn with_second_coordinates(
        mut self,
        device: &wgpu::Device,
        coordinates: &[[f32; 2]],
        maps: u32,
    ) -> Self {
        let buffer = device.make_buffer_init(&BufferInitDescriptor {
            label: Some("Second Texture Coordinates"),
            contents: bytemuck::cast_slice(coordinates),
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.second_coordinates = Some(SecondCoordinates {
            buffer: Arc::new(buffer),
            maps,
        });
        self
    }

    /// The maps that read the second texture coordinate: `SECOND_` bits, or 0.
    #[must_use]
    pub fn second_maps(&self) -> u32 {
        self.second_coordinates
            .as_ref()
            .map_or(0, |second| second.maps)
    }
}
