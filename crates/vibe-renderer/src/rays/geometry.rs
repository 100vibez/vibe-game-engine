//! The indexed geometry and instance metadata shared by both ray backends.

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::{Buffer, BufferUsages, Device};

use super::RayError;
use crate::work::CountedDevice;
use crate::{MeshData, Vertex};

/// An occurrence of a mesh, with the index of its material and an affine world transform.
/// The caller associates the instance index with its raster object for this scene revision.
#[derive(Debug, Clone, Copy)]
pub struct RayInstance {
    pub mesh: usize,
    pub material: usize,
    pub transform: Mat4,
    pub mask: u8,
}

impl RayInstance {
    /// An instance visible to all rays.
    #[must_use]
    pub fn new(mesh: usize, material: usize, transform: Mat4) -> Self {
        Self {
            mesh,
            material,
            transform,
            mask: 0xff,
        }
    }
}

/// Offsets in the indexed buffers, in vertices and indices rather than bytes.
#[derive(Debug, Clone, Copy)]
pub(super) struct MeshRange {
    pub first_vertex: u32,
    pub vertices: u32,
    pub first_index: u32,
    pub indices: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct InstanceData {
    model: [[f32; 4]; 4],
    first_vertex: u32,
    first_index: u32,
    material: u32,
    mask: u32,
}

pub(super) struct Geometry {
    pub vertices: Buffer,
    pub indices: Buffer,
    pub meshes: Vec<MeshRange>,
}

impl Geometry {
    pub fn new(
        device: &Device,
        meshes: &[MeshData],
        usage: BufferUsages,
    ) -> Result<Self, RayError> {
        let ranges = ranges(meshes)?;
        let vertex_size =
            ranges.iter().map(|m| u64::from(m.vertices)).sum::<u64>() * size_of::<Vertex>() as u64;
        let index_size = ranges.iter().map(|m| u64::from(m.indices)).sum::<u64>() * 4;
        check_size(device, "vertices", vertex_size)?;
        check_size(device, "indices", index_size)?;
        let vertices: Vec<_> = meshes
            .iter()
            .flat_map(|m| m.vertices.iter().copied())
            .collect();
        let indices: Vec<_> = meshes
            .iter()
            .flat_map(|m| m.indices.iter().copied())
            .collect();
        Ok(Self {
            vertices: storage(device, "Ray vertices", &vertices, usage)?,
            indices: storage(device, "Ray indices", &indices, usage)?,
            meshes: ranges,
        })
    }

    /// Reuse raster buffers for BLAS input. Pack shader-readable metadata in two storage
    /// buffers using GPU copies, preserving the raster's chunk-sorted triangle indices.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_raster(
        device: &Device,
        encoder: &mut wgpu::CommandEncoder,
        meshes: &[crate::GpuMesh],
    ) -> Result<Self, RayError> {
        let ranges = raster_ranges(meshes, super::hardware::raster_mesh_usage(device))?;
        let vertex_bytes =
            ranges.iter().map(|m| u64::from(m.vertices)).sum::<u64>() * size_of::<Vertex>() as u64;
        let index_bytes = ranges.iter().map(|m| u64::from(m.indices)).sum::<u64>() * 4;
        let vertices = raster_storage(
            device,
            "Raster ray vertices",
            vertex_bytes.max(size_of::<Vertex>() as u64),
        )?;
        let indices = raster_storage(device, "Raster ray indices", index_bytes.max(4))?;
        for (mesh, range) in meshes.iter().zip(&ranges) {
            encoder.copy_buffer_to_buffer(
                &mesh.vertex_buffer,
                0,
                &vertices,
                u64::from(range.first_vertex) * size_of::<Vertex>() as u64,
                u64::from(range.vertices) * size_of::<Vertex>() as u64,
            );
            encoder.copy_buffer_to_buffer(
                &mesh.index_buffer,
                0,
                &indices,
                u64::from(range.first_index) * 4,
                u64::from(range.indices) * 4,
            );
        }
        Ok(Self {
            vertices,
            indices,
            meshes: ranges,
        })
    }

    pub fn instances(
        &self,
        device: &Device,
        instances: &[RayInstance],
        materials: usize,
        raster: bool,
    ) -> Result<Buffer, RayError> {
        validate_instances(instances, self.meshes.len(), materials, raster)?;
        let data = instances
            .iter()
            .map(|instance| {
                let range = self.meshes[instance.mesh];
                InstanceData {
                    model: instance.transform.to_cols_array_2d(),
                    first_vertex: range.first_vertex,
                    first_index: range.first_index,
                    material: instance.material as u32,
                    mask: instance.mask.into(),
                }
            })
            .collect::<Vec<_>>();
        storage(device, "Ray instances", &data, BufferUsages::empty())
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn raster_storage(device: &Device, label: &str, size: u64) -> Result<Buffer, RayError> {
    check_size(device, label, size)?;
    Ok(device.make_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    }))
}

#[cfg(not(target_arch = "wasm32"))]
fn raster_ranges(
    meshes: &[crate::GpuMesh],
    required: BufferUsages,
) -> Result<Vec<MeshRange>, RayError> {
    let mut first_vertex = 0u32;
    let mut first_index = 0u32;
    let mut ranges = Vec::with_capacity(meshes.len());
    for mesh in meshes {
        let range = raster_range(mesh, required, first_vertex, first_index)?;
        let (vertices, indices) = (range.vertices, range.indices);
        ranges.push(range);
        first_vertex = first_vertex
            .checked_add(vertices)
            .ok_or_else(|| RayError::Limit("raster vertex count".into()))?;
        first_index = first_index
            .checked_add(indices)
            .ok_or_else(|| RayError::Limit("raster index count".into()))?;
    }
    Ok(ranges)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn raster_range(
    mesh: &crate::GpuMesh,
    required: BufferUsages,
    first_vertex: u32,
    first_index: u32,
) -> Result<MeshRange, RayError> {
    let vertex_bytes = mesh.vertex_buffer.size();
    let vertices = u32::try_from(vertex_bytes / size_of::<Vertex>() as u64)
        .map_err(|_| RayError::Limit("raster vertex count".into()))?;
    let indices = mesh.num_indices;
    if vertices == 0
        || !vertex_bytes.is_multiple_of(size_of::<Vertex>() as u64)
        || indices == 0
        || !indices.is_multiple_of(3)
        || u64::from(indices) * 4 > mesh.index_buffer.size()
        || !mesh.vertex_buffer.usage().contains(required)
        || !mesh.index_buffer.usage().contains(required)
    {
        return Err(RayError::Scene(
            "raster mesh lacks valid ray geometry".into(),
        ));
    }
    Ok(MeshRange {
        first_vertex,
        vertices,
        first_index,
        indices,
    })
}

fn ranges(meshes: &[MeshData]) -> Result<Vec<MeshRange>, RayError> {
    let mut first_vertex = 0u32;
    let mut first_index = 0u32;
    let mut ranges = Vec::new();
    for mesh in meshes {
        if mesh.vertices.is_empty()
            || mesh.indices.is_empty()
            || mesh.indices.len() % 3 != 0
            || mesh
                .indices
                .iter()
                .any(|&i| i as usize >= mesh.vertices.len())
            || mesh.vertices.iter().any(|v| {
                !v.position
                    .iter()
                    .chain(&v.uv)
                    .chain(&v.normal)
                    .all(|x| x.is_finite())
            })
        {
            return Err(RayError::Scene(
                "mesh must contain valid indexed triangles".into(),
            ));
        }
        let vertices = u32::try_from(mesh.vertices.len())
            .map_err(|_| RayError::Limit("vertex count".into()))?;
        let indices =
            u32::try_from(mesh.indices.len()).map_err(|_| RayError::Limit("index count".into()))?;
        ranges.push(MeshRange {
            first_vertex,
            vertices,
            first_index,
            indices,
        });
        first_vertex = first_vertex
            .checked_add(vertices)
            .ok_or_else(|| RayError::Limit("total vertex count".into()))?;
        first_index = first_index
            .checked_add(indices)
            .ok_or_else(|| RayError::Limit("total index count".into()))?;
    }
    Ok(ranges)
}

fn validate_instances(
    instances: &[RayInstance],
    meshes: usize,
    materials: usize,
    raster: bool,
) -> Result<(), RayError> {
    if instances.len() >= 1 << 24 || materials > u32::MAX as usize {
        return Err(RayError::Limit("instance or material count".into()));
    }
    for i in instances {
        if i.mesh >= meshes || i.material >= materials {
            return Err(RayError::Scene(
                "instance refers to an absent mesh or material".into(),
            ));
        }
        let m = i.transform;
        let determinant = m.determinant();
        if !m.is_finite()
            || (!raster && (!determinant.is_finite() || determinant == 0.0))
            || m.row(3) != glam::Vec4::W
        {
            return Err(RayError::Scene(
                "instance transform must be finite, affine and invertible".into(),
            ));
        }
    }
    Ok(())
}

pub(super) fn check_size(device: &Device, label: &str, bytes: u64) -> Result<(), RayError> {
    let limits = device.limits();
    if bytes > limits.max_storage_buffer_binding_size || bytes > limits.max_buffer_size {
        return Err(RayError::Limit(format!(
            "{label}: {bytes} bytes exceeds a buffer binding limit"
        )));
    }
    Ok(())
}

pub(super) fn storage<T: Pod + Zeroable>(
    device: &Device,
    label: &str,
    items: &[T],
    usage: BufferUsages,
) -> Result<Buffer, RayError> {
    let zero = T::zeroed();
    let contents = if items.is_empty() {
        bytemuck::bytes_of(&zero)
    } else {
        bytemuck::cast_slice(items)
    };
    check_size(device, label, contents.len() as u64)?;
    Ok(device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents,
        usage: BufferUsages::STORAGE | usage,
    }))
}
