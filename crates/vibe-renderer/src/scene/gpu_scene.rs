//! GPU Scene management for efficient GPU-driven rendering.
//!
//! This module provides the main `GpuScene` struct that coordinates all GPU
//! resources for scene rendering, including object transforms, materials,
//! and merged mesh buffers.

use super::{
    MaterialData, MaterialId, MergedMeshBuffer, MeshAllocation, MeshId, ObjectData, ObjectId,
    ObjectMetadata, DEFAULT_MATERIAL_CAPACITY, DEFAULT_OBJECT_CAPACITY,
};
use crate::mesh::MeshData;
use std::collections::HashSet;

/// GPU Scene manager for efficient GPU-driven rendering.
///
/// The `GpuScene` maintains all GPU resources needed for rendering a scene:
/// - Object transform data (model and normal matrices)
/// - Object metadata (bounding spheres, mesh/material IDs)
/// - Material data (PBR properties)
/// - Merged mesh buffers (concatenated vertex/index data)
///
/// It tracks dirty objects for incremental updates, minimizing GPU uploads.
///
/// # Architecture
///
/// Objects, materials, and meshes are stored in GPU storage buffers that can
/// be accessed by compute and fragment shaders. This enables GPU-driven
/// rendering techniques like:
/// - GPU frustum culling
/// - Indirect draw call generation
/// - Instance batching by material
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::scene::{GpuScene, MaterialData};
/// use vibe_renderer::mesh::MeshData;
/// use glam::Mat4;
///
/// let mut scene = GpuScene::new(&device);
///
/// // Add resources
/// let mesh_id = scene.add_mesh(&device, &queue, &MeshData::cube());
/// let material_id = scene.add_material(&queue, &MaterialData::default());
///
/// // Add an object
/// let object_id = scene.add_object(mesh_id, material_id, Mat4::IDENTITY);
///
/// // Update transform
/// scene.update_transform(object_id, Mat4::from_translation(glam::Vec3::Y));
///
/// // Flush changes to GPU
/// scene.flush_updates(&queue);
/// ```
pub struct GpuScene {
    // Object data
    /// GPU buffer for object transform data.
    object_data_buffer: wgpu::Buffer,

    /// GPU buffer for object metadata.
    object_metadata_buffer: wgpu::Buffer,

    /// CPU-side object data for incremental updates.
    object_data: Vec<ObjectData>,

    /// CPU-side object metadata.
    object_metadata: Vec<ObjectMetadata>,

    /// Set of object indices that have been modified since last flush.
    dirty_objects: HashSet<u32>,

    /// Current object capacity.
    object_capacity: u32,

    /// Next object index to assign.
    next_object_id: u32,

    // Material data
    /// GPU buffer for material data.
    material_buffer: wgpu::Buffer,

    /// CPU-side material data.
    materials: Vec<MaterialData>,

    /// Set of material indices that have been modified since last flush.
    dirty_materials: HashSet<u32>,

    /// Current material capacity.
    material_capacity: u32,

    /// Next material index to assign.
    next_material_id: u32,

    // Mesh data
    /// Merged mesh buffer containing all vertex/index data.
    mesh_buffer: MergedMeshBuffer,

    // Bind group resources
    /// Bind group layout for scene storage buffers.
    bind_group_layout: wgpu::BindGroupLayout,

    /// Bind group for scene storage buffers.
    bind_group: wgpu::BindGroup,

    /// Whether the bind group needs to be recreated.
    bind_group_dirty: bool,
}

impl GpuScene {
    /// Creates a new GPU scene with default capacity.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    #[must_use]
    pub fn new(device: &wgpu::Device) -> Self {
        Self::with_capacity(device, DEFAULT_OBJECT_CAPACITY, DEFAULT_MATERIAL_CAPACITY)
    }

    /// Creates a new GPU scene with specified capacities.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `object_capacity` - Initial object buffer capacity
    /// * `material_capacity` - Initial material buffer capacity
    #[must_use]
    pub fn with_capacity(
        device: &wgpu::Device,
        object_capacity: u32,
        material_capacity: u32,
    ) -> Self {
        // Create object data buffer
        let object_data_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Scene Object Data Buffer"),
            size: u64::from(object_capacity) * std::mem::size_of::<ObjectData>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create object metadata buffer
        let object_metadata_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Scene Object Metadata Buffer"),
            size: u64::from(object_capacity) * std::mem::size_of::<ObjectMetadata>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create material buffer
        let material_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Scene Material Buffer"),
            size: u64::from(material_capacity) * std::mem::size_of::<MaterialData>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create bind group layout
        let bind_group_layout = Self::create_bind_group_layout(device);

        // Create initial bind group
        let bind_group = Self::create_bind_group_internal(
            device,
            &bind_group_layout,
            &object_data_buffer,
            &object_metadata_buffer,
            &material_buffer,
        );

        // Create mesh buffer
        let mesh_buffer = MergedMeshBuffer::new(device);

        Self {
            object_data_buffer,
            object_metadata_buffer,
            object_data: Vec::with_capacity(object_capacity as usize),
            object_metadata: Vec::with_capacity(object_capacity as usize),
            dirty_objects: HashSet::new(),
            object_capacity,
            next_object_id: 0,
            material_buffer,
            materials: Vec::with_capacity(material_capacity as usize),
            dirty_materials: HashSet::new(),
            material_capacity,
            next_material_id: 0,
            mesh_buffer,
            bind_group_layout,
            bind_group,
            bind_group_dirty: false,
        }
    }

    /// Creates the bind group layout for scene storage buffers.
    ///
    /// This layout can be used to create pipelines that access scene data.
    ///
    /// # Layout
    ///
    /// - Binding 0: Object data buffer (storage, read-only)
    /// - Binding 1: Object metadata buffer (storage, read-only)
    /// - Binding 2: Material buffer (storage, read-only)
    #[must_use]
    pub fn create_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("GPU Scene Bind Group Layout"),
            entries: &[
                // Binding 0: Object data (transforms)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 1: Object metadata
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX
                        | wgpu::ShaderStages::FRAGMENT
                        | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 2: Materials
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        })
    }

    fn create_bind_group_internal(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        object_data_buffer: &wgpu::Buffer,
        object_metadata_buffer: &wgpu::Buffer,
        material_buffer: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("GPU Scene Bind Group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: object_data_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: object_metadata_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: material_buffer.as_entire_binding(),
                },
            ],
        })
    }

    /// Adds a mesh to the scene.
    ///
    /// The mesh data is uploaded to the merged mesh buffer.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The command queue
    /// * `mesh_data` - The mesh data to add
    ///
    /// # Returns
    ///
    /// A `MeshId` identifying this mesh.
    pub fn add_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh_data: &MeshData,
    ) -> MeshId {
        self.mesh_buffer.allocate_mesh(device, queue, mesh_data)
    }

    /// Adds a material to the scene.
    ///
    /// # Arguments
    ///
    /// * `queue` - The command queue
    /// * `material` - The material data to add
    ///
    /// # Returns
    ///
    /// A `MaterialId` identifying this material.
    pub fn add_material(&mut self, queue: &wgpu::Queue, material: &MaterialData) -> MaterialId {
        let id = MaterialId::new(self.next_material_id);
        self.next_material_id += 1;

        self.materials.push(*material);
        self.dirty_materials.insert(id.index());

        // Check if we need to grow the buffer
        if self.materials.len() as u32 > self.material_capacity {
            // Will be handled in flush_updates
            self.bind_group_dirty = true;
        }

        // Immediate upload for single material
        let offset = u64::from(id.index()) * std::mem::size_of::<MaterialData>() as u64;
        if offset < self.material_buffer.size() {
            queue.write_buffer(&self.material_buffer, offset, bytemuck::bytes_of(material));
            self.dirty_materials.remove(&id.index());
        }

        id
    }

    /// Adds an object to the scene.
    ///
    /// # Arguments
    ///
    /// * `mesh_id` - The mesh to use for this object
    /// * `material_id` - The material to use for this object
    /// * `transform` - The initial world transform
    ///
    /// # Returns
    ///
    /// An `ObjectId` identifying this object.
    pub fn add_object(
        &mut self,
        mesh_id: MeshId,
        material_id: MaterialId,
        transform: glam::Mat4,
    ) -> ObjectId {
        let id = ObjectId::new(self.next_object_id);
        self.next_object_id += 1;

        // Create object data
        let object_data = ObjectData::from_model(transform);
        self.object_data.push(object_data);

        // Create object metadata with default bounding sphere
        // (should be set properly by caller if needed)
        let metadata = ObjectMetadata::with_unit_sphere(mesh_id, material_id);
        self.object_metadata.push(metadata);

        // Mark as dirty
        self.dirty_objects.insert(id.index());

        // Check if we need to grow the buffer
        if self.object_data.len() as u32 > self.object_capacity {
            self.bind_group_dirty = true;
        }

        id
    }

    /// Adds an object with a custom bounding sphere.
    ///
    /// # Arguments
    ///
    /// * `mesh_id` - The mesh to use for this object
    /// * `material_id` - The material to use for this object
    /// * `transform` - The initial world transform
    /// * `bounding_center` - Center of the bounding sphere in local space
    /// * `bounding_radius` - Radius of the bounding sphere
    ///
    /// # Returns
    ///
    /// An `ObjectId` identifying this object.
    pub fn add_object_with_bounds(
        &mut self,
        mesh_id: MeshId,
        material_id: MaterialId,
        transform: glam::Mat4,
        bounding_center: glam::Vec3,
        bounding_radius: f32,
    ) -> ObjectId {
        let id = self.add_object(mesh_id, material_id, transform);

        // Update bounding sphere
        if let Some(metadata) = self.object_metadata.get_mut(id.index() as usize) {
            metadata.set_bounding_sphere(bounding_center, bounding_radius);
        }

        id
    }

    /// Updates the transform of an object.
    ///
    /// The change is queued and will be uploaded on the next `flush_updates` call.
    ///
    /// # Arguments
    ///
    /// * `object_id` - The object to update
    /// * `transform` - The new world transform
    ///
    /// # Returns
    ///
    /// `true` if the object was found and updated, `false` otherwise.
    pub fn update_transform(&mut self, object_id: ObjectId, transform: glam::Mat4) -> bool {
        let index = object_id.index() as usize;
        if let Some(data) = self.object_data.get_mut(index) {
            data.set_model(transform);
            self.dirty_objects.insert(object_id.index());
            true
        } else {
            false
        }
    }

    /// Updates the bounding sphere of an object.
    ///
    /// # Arguments
    ///
    /// * `object_id` - The object to update
    /// * `center` - New bounding sphere center
    /// * `radius` - New bounding sphere radius
    ///
    /// # Returns
    ///
    /// `true` if the object was found and updated, `false` otherwise.
    pub fn update_bounding_sphere(
        &mut self,
        object_id: ObjectId,
        center: glam::Vec3,
        radius: f32,
    ) -> bool {
        let index = object_id.index() as usize;
        if let Some(metadata) = self.object_metadata.get_mut(index) {
            metadata.set_bounding_sphere(center, radius);
            self.dirty_objects.insert(object_id.index());
            true
        } else {
            false
        }
    }

    /// Sets the visibility of an object.
    ///
    /// # Arguments
    ///
    /// * `object_id` - The object to update
    /// * `visible` - Whether the object should be visible
    ///
    /// # Returns
    ///
    /// `true` if the object was found and updated, `false` otherwise.
    pub fn set_object_visible(&mut self, object_id: ObjectId, visible: bool) -> bool {
        let index = object_id.index() as usize;
        if let Some(metadata) = self.object_metadata.get_mut(index) {
            metadata.set_visible(visible);
            self.dirty_objects.insert(object_id.index());
            true
        } else {
            false
        }
    }

    /// Updates a material.
    ///
    /// # Arguments
    ///
    /// * `material_id` - The material to update
    /// * `material` - The new material data
    ///
    /// # Returns
    ///
    /// `true` if the material was found and updated, `false` otherwise.
    pub fn update_material(&mut self, material_id: MaterialId, material: &MaterialData) -> bool {
        let index = material_id.index() as usize;
        if let Some(mat) = self.materials.get_mut(index) {
            *mat = *material;
            self.dirty_materials.insert(material_id.index());
            true
        } else {
            false
        }
    }

    /// Removes an object from the scene by hiding it.
    ///
    /// Note: This does not actually remove the object from the buffer; it marks
    /// the object as invisible. For GPU-driven rendering, invisible objects are
    /// skipped during culling. Full removal would require compaction.
    ///
    /// # Arguments
    ///
    /// * `object_id` - The object to remove
    ///
    /// # Returns
    ///
    /// `true` if the object was found and hidden, `false` otherwise.
    pub fn remove_object(&mut self, object_id: ObjectId) -> bool {
        self.set_object_visible(object_id, false)
    }

    /// Registers a mesh by its draw parameters without uploading vertex data.
    ///
    /// This is used when mesh data is already in a separate GPU buffer (e.g.,
    /// when using pre-existing mesh assets). The mesh is registered with its
    /// draw parameters so objects can reference it.
    ///
    /// # Arguments
    ///
    /// * `index_count` - Number of indices for this mesh
    /// * `first_index` - Offset into the index buffer
    /// * `base_vertex` - Base vertex offset
    /// * `bounding_radius` - Approximate bounding sphere radius for culling
    ///
    /// # Returns
    ///
    /// A `MeshId` that can be used to reference this mesh.
    pub fn register_mesh(
        &mut self,
        index_count: u32,
        first_index: u32,
        base_vertex: i32,
        bounding_radius: f32,
    ) -> MeshId {
        // Register with the mesh buffer tracker (no actual data upload)
        self.mesh_buffer
            .register_external(index_count, first_index, base_vertex, bounding_radius)
    }

    /// Flushes all pending updates to the GPU.
    ///
    /// This should be called once per frame before rendering.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device (needed if buffers need to grow)
    /// * `queue` - The command queue for uploading data
    pub fn flush_updates(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        // Check if we need to grow object buffers
        let object_count = self.object_data.len() as u32;
        if object_count > self.object_capacity {
            self.grow_object_buffers(device, object_count);
        }

        // Check if we need to grow material buffer
        let material_count = self.materials.len() as u32;
        if material_count > self.material_capacity {
            self.grow_material_buffer(device, material_count);
        }

        // Upload dirty objects
        for &index in &self.dirty_objects {
            let idx = index as usize;
            if idx < self.object_data.len() {
                // Upload object data
                let offset = u64::from(index) * std::mem::size_of::<ObjectData>() as u64;
                queue.write_buffer(
                    &self.object_data_buffer,
                    offset,
                    bytemuck::bytes_of(&self.object_data[idx]),
                );

                // Upload object metadata
                let meta_offset = u64::from(index) * std::mem::size_of::<ObjectMetadata>() as u64;
                queue.write_buffer(
                    &self.object_metadata_buffer,
                    meta_offset,
                    bytemuck::bytes_of(&self.object_metadata[idx]),
                );
            }
        }
        self.dirty_objects.clear();

        // Upload dirty materials
        for &index in &self.dirty_materials {
            let idx = index as usize;
            if idx < self.materials.len() {
                let offset = u64::from(index) * std::mem::size_of::<MaterialData>() as u64;
                queue.write_buffer(
                    &self.material_buffer,
                    offset,
                    bytemuck::bytes_of(&self.materials[idx]),
                );
            }
        }
        self.dirty_materials.clear();

        // Recreate bind group if needed
        if self.bind_group_dirty {
            self.bind_group = Self::create_bind_group_internal(
                device,
                &self.bind_group_layout,
                &self.object_data_buffer,
                &self.object_metadata_buffer,
                &self.material_buffer,
            );
            self.bind_group_dirty = false;
        }
    }

    fn grow_object_buffers(&mut self, device: &wgpu::Device, required: u32) {
        let new_capacity = (self.object_capacity * 2).max(required);

        // Create new object data buffer
        self.object_data_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Scene Object Data Buffer"),
            size: u64::from(new_capacity) * std::mem::size_of::<ObjectData>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create new object metadata buffer
        self.object_metadata_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Scene Object Metadata Buffer"),
            size: u64::from(new_capacity) * std::mem::size_of::<ObjectMetadata>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        self.object_capacity = new_capacity;
        self.bind_group_dirty = true;

        // Mark all objects as dirty for re-upload
        for i in 0..self.object_data.len() as u32 {
            self.dirty_objects.insert(i);
        }

        log::debug!(
            "Grew object buffers: capacity {} -> {}",
            self.object_capacity / 2,
            new_capacity
        );
    }

    fn grow_material_buffer(&mut self, device: &wgpu::Device, required: u32) {
        let new_capacity = (self.material_capacity * 2).max(required);

        self.material_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Scene Material Buffer"),
            size: u64::from(new_capacity) * std::mem::size_of::<MaterialData>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        self.material_capacity = new_capacity;
        self.bind_group_dirty = true;

        // Mark all materials as dirty for re-upload
        for i in 0..self.materials.len() as u32 {
            self.dirty_materials.insert(i);
        }

        log::debug!(
            "Grew material buffer: capacity {} -> {}",
            self.material_capacity / 2,
            new_capacity
        );
    }

    /// Returns a reference to the bind group layout.
    #[inline]
    #[must_use]
    pub fn bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bind_group_layout
    }

    /// Returns a reference to the bind group.
    #[inline]
    #[must_use]
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// Returns a reference to the merged mesh buffer.
    #[inline]
    #[must_use]
    pub fn mesh_buffer(&self) -> &MergedMeshBuffer {
        &self.mesh_buffer
    }

    /// Returns a reference to the object data GPU buffer.
    ///
    /// This buffer contains per-object transform matrices (model and normal).
    /// Used for indirect rendering bind groups.
    #[inline]
    #[must_use]
    pub fn object_buffer(&self) -> &wgpu::Buffer {
        &self.object_data_buffer
    }

    /// Returns a reference to the object metadata GPU buffer.
    ///
    /// This buffer contains per-object metadata (bounding sphere, mesh/material IDs).
    /// Used for indirect rendering bind groups.
    #[inline]
    #[must_use]
    pub fn object_metadata_buffer(&self) -> &wgpu::Buffer {
        &self.object_metadata_buffer
    }

    /// Returns a reference to the material GPU buffer.
    ///
    /// This buffer contains material data for all materials in the scene.
    /// Used for indirect rendering bind groups.
    #[inline]
    #[must_use]
    pub fn material_buffer(&self) -> &wgpu::Buffer {
        &self.material_buffer
    }

    /// Returns the mesh allocation for a given mesh ID.
    #[inline]
    #[must_use]
    pub fn get_mesh_allocation(&self, mesh_id: MeshId) -> Option<&MeshAllocation> {
        self.mesh_buffer.get_allocation(mesh_id)
    }

    /// Returns the object data for a given object ID.
    #[inline]
    #[must_use]
    pub fn get_object_data(&self, object_id: ObjectId) -> Option<&ObjectData> {
        self.object_data.get(object_id.index() as usize)
    }

    /// Returns the object metadata for a given object ID.
    #[inline]
    #[must_use]
    pub fn get_object_metadata(&self, object_id: ObjectId) -> Option<&ObjectMetadata> {
        self.object_metadata.get(object_id.index() as usize)
    }

    /// Returns the material data for a given material ID.
    #[inline]
    #[must_use]
    pub fn get_material(&self, material_id: MaterialId) -> Option<&MaterialData> {
        self.materials.get(material_id.index() as usize)
    }

    /// Returns the number of objects in the scene.
    #[inline]
    #[must_use]
    pub fn object_count(&self) -> usize {
        self.object_data.len()
    }

    /// Returns the number of materials in the scene.
    #[inline]
    #[must_use]
    pub fn material_count(&self) -> usize {
        self.materials.len()
    }

    /// Returns the number of meshes in the scene.
    #[inline]
    #[must_use]
    pub fn mesh_count(&self) -> usize {
        self.mesh_buffer.mesh_count()
    }

    /// Returns whether there are pending updates.
    #[inline]
    #[must_use]
    pub fn has_pending_updates(&self) -> bool {
        !self.dirty_objects.is_empty() || !self.dirty_materials.is_empty() || self.bind_group_dirty
    }

    /// Returns the number of dirty objects pending upload.
    #[inline]
    #[must_use]
    pub fn dirty_object_count(&self) -> usize {
        self.dirty_objects.len()
    }

    /// Returns an iterator over all object IDs.
    pub fn object_ids(&self) -> impl Iterator<Item = ObjectId> + '_ {
        (0..self.object_data.len() as u32).map(ObjectId::new)
    }

    /// Returns an iterator over all material IDs.
    pub fn material_ids(&self) -> impl Iterator<Item = MaterialId> + '_ {
        (0..self.materials.len() as u32).map(MaterialId::new)
    }

    /// Clears all scene data.
    ///
    /// Note: This does not deallocate GPU buffers, but resets all state.
    pub fn clear(&mut self) {
        self.object_data.clear();
        self.object_metadata.clear();
        self.dirty_objects.clear();
        self.next_object_id = 0;

        self.materials.clear();
        self.dirty_materials.clear();
        self.next_material_id = 0;

        self.mesh_buffer.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_capacities() {
        assert_eq!(DEFAULT_OBJECT_CAPACITY, 1024);
        assert_eq!(DEFAULT_MATERIAL_CAPACITY, 256);
    }
}
