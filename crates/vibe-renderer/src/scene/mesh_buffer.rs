//! Merged mesh buffer for GPU-driven rendering.
//!
//! This module provides a system for concatenating all mesh vertices and indices
//! into single GPU buffers, enabling efficient GPU-driven rendering with indirect
//! draw calls.

use super::{MeshId, DEFAULT_INDEX_CAPACITY, DEFAULT_VERTEX_CAPACITY};
use crate::mesh::MeshData;
use crate::vertex::Vertex;
use std::collections::HashMap;

/// Information about a mesh allocation within the merged buffer.
///
/// This structure describes where a mesh's data is located within the
/// merged vertex and index buffers.
#[derive(Clone, Copy, Debug)]
pub struct MeshAllocation {
    /// Starting vertex index in the merged vertex buffer.
    pub vertex_offset: u32,

    /// Number of vertices in this mesh.
    pub vertex_count: u32,

    /// Starting index in the merged index buffer.
    pub index_offset: u32,

    /// Number of indices in this mesh.
    pub index_count: u32,
}

impl MeshAllocation {
    /// Returns the byte offset into the vertex buffer.
    #[inline]
    #[must_use]
    pub fn vertex_byte_offset(&self) -> u64 {
        u64::from(self.vertex_offset) * std::mem::size_of::<Vertex>() as u64
    }

    /// Returns the byte offset into the index buffer.
    #[inline]
    #[must_use]
    pub fn index_byte_offset(&self) -> u64 {
        u64::from(self.index_offset) * std::mem::size_of::<u32>() as u64
    }
}

/// Merged mesh buffer that concatenates all mesh data into single GPU buffers.
///
/// This enables efficient GPU-driven rendering by allowing all meshes to be
/// drawn using indirect draw calls from a single pair of vertex/index buffers.
///
/// # Architecture
///
/// Instead of maintaining separate buffers per mesh, all vertex and index data
/// is stored in large contiguous buffers. Each mesh is assigned an allocation
/// (offset and count) within these buffers.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::scene::MergedMeshBuffer;
/// use vibe_renderer::mesh::MeshData;
///
/// let mut buffer = MergedMeshBuffer::new(&device);
///
/// // Add some meshes
/// let cube_id = buffer.allocate_mesh(&device, &MeshData::cube());
/// let sphere_id = buffer.allocate_mesh(&device, &MeshData::sphere_default());
///
/// // Get allocation info for rendering
/// let cube_alloc = buffer.get_allocation(cube_id).unwrap();
/// println!("Cube: {} vertices at offset {}", cube_alloc.vertex_count, cube_alloc.vertex_offset);
/// ```
pub struct MergedMeshBuffer {
    /// GPU buffer containing all vertices.
    vertex_buffer: wgpu::Buffer,

    /// GPU buffer containing all indices.
    index_buffer: wgpu::Buffer,

    /// Current vertex capacity (in number of vertices).
    vertex_capacity: u32,

    /// Current index capacity (in number of indices).
    index_capacity: u32,

    /// Next available vertex offset.
    next_vertex: u32,

    /// Next available index offset.
    next_index: u32,

    /// Mesh allocations indexed by `MeshId`.
    allocations: HashMap<MeshId, MeshAllocation>,

    /// Next mesh ID to assign.
    next_mesh_id: u32,

    /// CPU-side vertex data for buffer rebuilding.
    vertices: Vec<Vertex>,

    /// CPU-side index data for buffer rebuilding.
    indices: Vec<u32>,
}

impl MergedMeshBuffer {
    /// Creates a new merged mesh buffer with default capacity.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    #[must_use]
    pub fn new(device: &wgpu::Device) -> Self {
        Self::with_capacity(device, DEFAULT_VERTEX_CAPACITY, DEFAULT_INDEX_CAPACITY)
    }

    /// Creates a new merged mesh buffer with specified capacity.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `vertex_capacity` - Initial vertex buffer capacity (in vertices)
    /// * `index_capacity` - Initial index buffer capacity (in indices)
    #[must_use]
    pub fn with_capacity(device: &wgpu::Device, vertex_capacity: u32, index_capacity: u32) -> Self {
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Merged Vertex Buffer"),
            size: u64::from(vertex_capacity) * std::mem::size_of::<Vertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Merged Index Buffer"),
            size: u64::from(index_capacity) * std::mem::size_of::<u32>() as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            vertex_buffer,
            index_buffer,
            vertex_capacity,
            index_capacity,
            next_vertex: 0,
            next_index: 0,
            allocations: HashMap::new(),
            next_mesh_id: 0,
            vertices: Vec::with_capacity(vertex_capacity as usize),
            indices: Vec::with_capacity(index_capacity as usize),
        }
    }

    /// Allocates space for a mesh in the merged buffer.
    ///
    /// This method adds the mesh data to the buffer and returns a `MeshId`
    /// that can be used to reference this mesh later.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device (needed if buffer needs to grow)
    /// * `queue` - The command queue for uploading data
    /// * `mesh_data` - The mesh data to allocate
    ///
    /// # Returns
    ///
    /// A `MeshId` identifying this mesh allocation.
    pub fn allocate_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh_data: &MeshData,
    ) -> MeshId {
        let vertex_count = mesh_data.vertices.len() as u32;
        let index_count = mesh_data.indices.len() as u32;

        // Check if we need to grow the buffers
        let needs_vertex_grow = self.next_vertex + vertex_count > self.vertex_capacity;
        let needs_index_grow = self.next_index + index_count > self.index_capacity;

        if needs_vertex_grow || needs_index_grow {
            self.grow_buffers(device, queue, vertex_count, index_count);
        }

        // Record the allocation
        let allocation = MeshAllocation {
            vertex_offset: self.next_vertex,
            vertex_count,
            index_offset: self.next_index,
            index_count,
        };

        // Adjust indices to be relative to vertex offset
        let adjusted_indices: Vec<u32> = mesh_data
            .indices
            .iter()
            .map(|&i| i + self.next_vertex)
            .collect();

        // Upload vertex data
        let vertex_byte_offset = u64::from(self.next_vertex) * std::mem::size_of::<Vertex>() as u64;
        queue.write_buffer(
            &self.vertex_buffer,
            vertex_byte_offset,
            bytemuck::cast_slice(&mesh_data.vertices),
        );

        // Upload index data
        let index_byte_offset = u64::from(self.next_index) * std::mem::size_of::<u32>() as u64;
        queue.write_buffer(
            &self.index_buffer,
            index_byte_offset,
            bytemuck::cast_slice(&adjusted_indices),
        );

        // Store CPU-side copies for potential buffer rebuilding
        self.vertices.extend_from_slice(&mesh_data.vertices);
        self.indices.extend_from_slice(&adjusted_indices);

        // Update offsets
        self.next_vertex += vertex_count;
        self.next_index += index_count;

        // Assign and store mesh ID
        let mesh_id = MeshId::new(self.next_mesh_id);
        self.next_mesh_id += 1;
        self.allocations.insert(mesh_id, allocation);

        mesh_id
    }

    /// Returns the allocation information for a mesh.
    ///
    /// # Arguments
    ///
    /// * `mesh_id` - The ID of the mesh to look up
    ///
    /// # Returns
    ///
    /// The mesh allocation if found, or `None` if the mesh ID is invalid.
    #[inline]
    #[must_use]
    pub fn get_allocation(&self, mesh_id: MeshId) -> Option<&MeshAllocation> {
        self.allocations.get(&mesh_id)
    }

    /// Returns a reference to the merged vertex buffer.
    #[inline]
    #[must_use]
    pub fn vertex_buffer(&self) -> &wgpu::Buffer {
        &self.vertex_buffer
    }

    /// Returns a reference to the merged index buffer.
    #[inline]
    #[must_use]
    pub fn index_buffer(&self) -> &wgpu::Buffer {
        &self.index_buffer
    }

    /// Returns the total number of vertices currently allocated.
    #[inline]
    #[must_use]
    pub fn vertex_count(&self) -> u32 {
        self.next_vertex
    }

    /// Returns the total number of indices currently allocated.
    #[inline]
    #[must_use]
    pub fn index_count(&self) -> u32 {
        self.next_index
    }

    /// Returns the current vertex buffer capacity.
    #[inline]
    #[must_use]
    pub fn vertex_capacity(&self) -> u32 {
        self.vertex_capacity
    }

    /// Returns the current index buffer capacity.
    #[inline]
    #[must_use]
    pub fn index_capacity(&self) -> u32 {
        self.index_capacity
    }

    /// Returns the number of meshes currently allocated.
    #[inline]
    #[must_use]
    pub fn mesh_count(&self) -> usize {
        self.allocations.len()
    }

    /// Returns whether the buffer is empty.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.allocations.is_empty()
    }

    /// Grows the buffers to accommodate additional data.
    fn grow_buffers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        additional_vertices: u32,
        additional_indices: u32,
    ) {
        // Calculate new capacities (double or fit new data, whichever is larger)
        let required_vertices = self.next_vertex + additional_vertices;
        let required_indices = self.next_index + additional_indices;

        let new_vertex_capacity = (self.vertex_capacity * 2).max(required_vertices);
        let new_index_capacity = (self.index_capacity * 2).max(required_indices);

        // Create new buffers
        let new_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Merged Vertex Buffer"),
            size: u64::from(new_vertex_capacity) * std::mem::size_of::<Vertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let new_index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Merged Index Buffer"),
            size: u64::from(new_index_capacity) * std::mem::size_of::<u32>() as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Copy existing data from CPU-side copies
        if !self.vertices.is_empty() {
            queue.write_buffer(&new_vertex_buffer, 0, bytemuck::cast_slice(&self.vertices));
        }
        if !self.indices.is_empty() {
            queue.write_buffer(&new_index_buffer, 0, bytemuck::cast_slice(&self.indices));
        }

        // Replace old buffers
        self.vertex_buffer = new_vertex_buffer;
        self.index_buffer = new_index_buffer;
        self.vertex_capacity = new_vertex_capacity;
        self.index_capacity = new_index_capacity;

        log::debug!(
            "Grew mesh buffers: vertices {} -> {}, indices {} -> {}",
            self.vertex_capacity / 2,
            new_vertex_capacity,
            self.index_capacity / 2,
            new_index_capacity
        );
    }

    /// Clears all mesh allocations and resets the buffer.
    ///
    /// Note: This does not shrink the GPU buffers, but resets the allocation
    /// state so they can be reused.
    pub fn clear(&mut self) {
        self.next_vertex = 0;
        self.next_index = 0;
        self.next_mesh_id = 0;
        self.allocations.clear();
        self.vertices.clear();
        self.indices.clear();
    }

    /// Registers an external mesh by its draw parameters.
    ///
    /// This is used when mesh data is stored in a separate buffer (e.g., when
    /// using pre-existing mesh assets). The mesh is registered with draw parameters
    /// so objects can reference it for culling and rendering.
    ///
    /// Note: This does not add any data to the merged buffers.
    ///
    /// # Arguments
    ///
    /// * `index_count` - Number of indices for this mesh
    /// * `first_index` - Offset into the index buffer
    /// * `base_vertex` - Base vertex offset
    /// * `_bounding_radius` - Approximate bounding sphere radius (stored for reference)
    ///
    /// # Returns
    ///
    /// A `MeshId` that can be used to reference this mesh.
    pub fn register_external(
        &mut self,
        index_count: u32,
        first_index: u32,
        base_vertex: i32,
        _bounding_radius: f32,
    ) -> MeshId {
        // Create an allocation record (offsets are external, not in merged buffer)
        let allocation = MeshAllocation {
            vertex_offset: base_vertex as u32,
            vertex_count: 0, // Unknown for external meshes
            index_offset: first_index,
            index_count,
        };

        // Assign and store mesh ID
        let mesh_id = MeshId::new(self.next_mesh_id);
        self.next_mesh_id += 1;
        self.allocations.insert(mesh_id, allocation);

        mesh_id
    }

    /// Returns an iterator over all mesh allocations.
    pub fn iter_allocations(&self) -> impl Iterator<Item = (MeshId, &MeshAllocation)> {
        self.allocations.iter().map(|(&id, alloc)| (id, alloc))
    }
}

/// Builder for creating a `MergedMeshBuffer` with custom settings.
#[allow(dead_code)] // Public API for custom mesh buffer configuration
pub struct MergedMeshBufferBuilder {
    vertex_capacity: u32,
    index_capacity: u32,
}

#[allow(dead_code)] // Public API for custom mesh buffer configuration
impl MergedMeshBufferBuilder {
    /// Creates a new builder with default settings.
    #[must_use]
    pub fn new() -> Self {
        Self {
            vertex_capacity: DEFAULT_VERTEX_CAPACITY,
            index_capacity: DEFAULT_INDEX_CAPACITY,
        }
    }

    /// Sets the initial vertex buffer capacity.
    #[must_use]
    pub fn vertex_capacity(mut self, capacity: u32) -> Self {
        self.vertex_capacity = capacity;
        self
    }

    /// Sets the initial index buffer capacity.
    #[must_use]
    pub fn index_capacity(mut self, capacity: u32) -> Self {
        self.index_capacity = capacity;
        self
    }

    /// Builds the `MergedMeshBuffer`.
    #[must_use]
    pub fn build(self, device: &wgpu::Device) -> MergedMeshBuffer {
        MergedMeshBuffer::with_capacity(device, self.vertex_capacity, self.index_capacity)
    }
}

impl Default for MergedMeshBufferBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mesh_allocation_byte_offsets() {
        let alloc = MeshAllocation {
            vertex_offset: 100,
            vertex_count: 50,
            index_offset: 200,
            index_count: 150,
        };

        assert_eq!(
            alloc.vertex_byte_offset(),
            100 * std::mem::size_of::<Vertex>() as u64
        );
        assert_eq!(
            alloc.index_byte_offset(),
            200 * std::mem::size_of::<u32>() as u64
        );
    }

    #[test]
    fn test_builder_defaults() {
        let builder = MergedMeshBufferBuilder::new();
        assert_eq!(builder.vertex_capacity, DEFAULT_VERTEX_CAPACITY);
        assert_eq!(builder.index_capacity, DEFAULT_INDEX_CAPACITY);
    }

    #[test]
    fn test_builder_custom_capacity() {
        let builder = MergedMeshBufferBuilder::new()
            .vertex_capacity(1000)
            .index_capacity(2000);

        assert_eq!(builder.vertex_capacity, 1000);
        assert_eq!(builder.index_capacity, 2000);
    }
}
