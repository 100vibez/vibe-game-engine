//! GPU-driven frustum culling pipeline.
//!
//! This module provides a compute-based culling pipeline that performs
//! frustum culling on the GPU. Objects are tested against the view frustum
//! in parallel, and visible objects have their draw commands written to
//! an indirect draw buffer.
//!
//! # Architecture
//!
//! The pipeline operates in a single compute pass:
//! 1. Load object transform and bounding sphere
//! 2. Transform bounding sphere to world space
//! 3. Test against 6 frustum planes
//! 4. Write indirect draw command for visible objects
//!
//! # Performance
//!
//! GPU culling provides significant performance benefits for scenes with
//! many objects:
//! - Eliminates CPU-GPU synchronization for visibility queries
//! - Parallelizes culling across thousands of GPU threads
//! - Reduces draw call overhead via indirect rendering
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::culling::{GpuCullingPipeline, CullingConfig};
//!
//! // Create the culling pipeline
//! let config = CullingConfig::default();
//! let pipeline = GpuCullingPipeline::new(&device, config);
//!
//! // Each frame:
//! // 1. Update object data buffer
//! pipeline.update_objects(&queue, &objects);
//!
//! // 2. Run culling pass
//! let frustum = Frustum::from_view_proj(&view_proj);
//! pipeline.cull(&device, &mut encoder, &queue, &frustum, camera_pos);
//!
//! // 3. Use indirect draw buffer for rendering
//! render_pass.multi_draw_indexed_indirect(
//!     pipeline.draw_command_buffer(),
//!     0,
//!     pipeline.max_objects(),
//! );
//! ```
//!
//! # Buffer Layout
//!
//! The pipeline manages several GPU buffers:
//! - **Object Buffer**: Input data for all objects (transforms, bounds)
//! - **Mesh Descriptors**: Draw parameters for each unique mesh
//! - **Draw Commands**: Output indirect draw commands for visible objects
//! - **Draw Count**: Atomic counter of visible objects
//! - **Visible Indices**: Object indices for instancing/batching

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::{BindGroup, BindGroupLayout, Buffer, BufferUsages, ComputePipeline, Device, Queue};

use super::frustum::Frustum;
use crate::shader;

/// Embedded GPU culling shader source.
pub const GPU_CULL_SHADER: &str = include_str!("../shaders/gpu_cull.wgsl");

/// Default workgroup size matching the shader.
pub const WORKGROUP_SIZE: u32 = 64;

/// Maximum number of objects that can be culled in a single pass.
/// Can be increased if needed, but affects buffer sizes.
pub const DEFAULT_MAX_OBJECTS: u32 = 65536;

/// Maximum number of unique mesh descriptors.
pub const DEFAULT_MAX_MESHES: u32 = 4096;

/// Per-object instance data for GPU culling.
///
/// This structure is uploaded to the GPU and contains all information
/// needed to determine visibility and generate draw commands.
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
#[repr(C)]
pub struct ObjectData {
    /// World transform matrix (model to world) as column-major 4x4.
    pub transform: [[f32; 4]; 4],
    /// Bounding sphere in local space: xyz = center, w = radius.
    pub bounding_sphere: [f32; 4],
    /// Index into the mesh descriptor array.
    pub mesh_id: u32,
    /// Material index for batching (optional).
    pub material_id: u32,
    /// Bit flags for object state.
    /// - Bit 0: enabled (1 = should be rendered)
    /// - Bit 1: `cast_shadow`
    /// - Bit 2: `receive_shadow`
    pub flags: u32,
    /// Padding to ensure 16-byte alignment.
    pub _padding: u32,
}

impl ObjectData {
    /// Flag indicating the object is enabled for rendering.
    pub const FLAG_ENABLED: u32 = 1 << 0;
    /// Flag indicating the object casts shadows.
    pub const FLAG_CAST_SHADOW: u32 = 1 << 1;
    /// Flag indicating the object receives shadows.
    pub const FLAG_RECEIVE_SHADOW: u32 = 1 << 2;

    /// Creates a new object data with default flags (enabled, casts and receives shadows).
    #[must_use]
    pub fn new(
        transform: Mat4,
        bounding_center: Vec3,
        bounding_radius: f32,
        mesh_id: u32,
        material_id: u32,
    ) -> Self {
        Self {
            transform: transform.to_cols_array_2d(),
            bounding_sphere: [
                bounding_center.x,
                bounding_center.y,
                bounding_center.z,
                bounding_radius,
            ],
            mesh_id,
            material_id,
            flags: Self::FLAG_ENABLED | Self::FLAG_CAST_SHADOW | Self::FLAG_RECEIVE_SHADOW,
            _padding: 0,
        }
    }

    /// Sets the transform matrix.
    #[inline]
    pub fn set_transform(&mut self, transform: Mat4) {
        self.transform = transform.to_cols_array_2d();
    }

    /// Returns the transform as a glam Mat4.
    #[inline]
    #[must_use]
    pub fn get_transform(&self) -> Mat4 {
        Mat4::from_cols_array_2d(&self.transform)
    }

    /// Sets the bounding sphere.
    #[inline]
    pub fn set_bounding_sphere(&mut self, center: Vec3, radius: f32) {
        self.bounding_sphere = [center.x, center.y, center.z, radius];
    }

    /// Returns the bounding sphere center.
    #[inline]
    #[must_use]
    pub fn bounding_center(&self) -> Vec3 {
        Vec3::new(
            self.bounding_sphere[0],
            self.bounding_sphere[1],
            self.bounding_sphere[2],
        )
    }

    /// Returns the bounding sphere radius.
    #[inline]
    #[must_use]
    pub fn bounding_radius(&self) -> f32 {
        self.bounding_sphere[3]
    }

    /// Sets whether the object is enabled for rendering.
    #[inline]
    pub fn set_enabled(&mut self, enabled: bool) {
        if enabled {
            self.flags |= Self::FLAG_ENABLED;
        } else {
            self.flags &= !Self::FLAG_ENABLED;
        }
    }

    /// Returns whether the object is enabled for rendering.
    #[inline]
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        (self.flags & Self::FLAG_ENABLED) != 0
    }
}

/// Mesh descriptor containing draw parameters.
///
/// One entry per unique mesh asset. Objects reference these by `mesh_id`.
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
#[repr(C)]
pub struct MeshDescriptor {
    /// Number of indices to draw.
    pub index_count: u32,
    /// Offset into the index buffer.
    pub first_index: u32,
    /// Value added to vertex index before indexing into vertex buffer.
    pub base_vertex: i32,
    /// Padding for 16-byte alignment.
    pub _padding: u32,
}

impl MeshDescriptor {
    /// Creates a new mesh descriptor.
    #[must_use]
    pub fn new(index_count: u32, first_index: u32, base_vertex: i32) -> Self {
        Self {
            index_count,
            first_index,
            base_vertex,
            _padding: 0,
        }
    }
}

/// Indirect draw command matching wgpu's `DrawIndexedIndirect` layout.
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
#[repr(C)]
pub struct DrawIndexedIndirect {
    /// Number of indices to draw.
    pub index_count: u32,
    /// Number of instances to draw.
    pub instance_count: u32,
    /// Offset into the index buffer.
    pub first_index: u32,
    /// Value added to vertex index.
    pub base_vertex: i32,
    /// First instance to draw (used as object index).
    pub first_instance: u32,
}

/// Uniform data for the culling shader.
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
#[repr(C)]
pub struct CullUniforms {
    /// Frustum planes as [f32; 4] arrays (normal.xyz, d).
    pub frustum_planes: [[f32; 4]; 6],
    /// Camera position in world space (xyz) with padding (w).
    pub camera_position: [f32; 4],
}

impl CullUniforms {
    /// Creates culling uniforms from a frustum and camera position.
    #[must_use]
    pub fn new(frustum: &Frustum, camera_position: Vec3, object_count: u32) -> Self {
        let planes = frustum.as_vec4_array();
        Self {
            frustum_planes: [
                planes[0].to_array(),
                planes[1].to_array(),
                planes[2].to_array(),
                planes[3].to_array(),
                planes[4].to_array(),
                planes[5].to_array(),
            ],
            camera_position: [
                camera_position.x,
                camera_position.y,
                camera_position.z,
                object_count as f32,
            ],
        }
    }

    /// Returns the object count from the packed `camera_position.w` field.
    #[inline]
    #[must_use]
    pub fn object_count(&self) -> u32 {
        self.camera_position[3] as u32
    }
}

/// Configuration for the GPU culling pipeline.
#[derive(Clone, Copy, Debug)]
pub struct CullingConfig {
    /// Maximum number of objects that can be processed.
    pub max_objects: u32,
    /// Maximum number of unique mesh descriptors.
    pub max_meshes: u32,
}

impl Default for CullingConfig {
    fn default() -> Self {
        Self {
            max_objects: DEFAULT_MAX_OBJECTS,
            max_meshes: DEFAULT_MAX_MESHES,
        }
    }
}

impl CullingConfig {
    /// Creates a configuration with custom limits.
    #[must_use]
    pub fn new(max_objects: u32, max_meshes: u32) -> Self {
        Self {
            max_objects,
            max_meshes,
        }
    }
}

/// GPU-driven frustum culling pipeline.
///
/// Performs frustum culling on the GPU using a compute shader.
/// Visible objects have their draw commands written to an indirect
/// draw buffer, enabling efficient GPU-driven rendering.
pub struct GpuCullingPipeline {
    /// Configuration for buffer sizes.
    config: CullingConfig,

    /// Compute pipeline for culling.
    pipeline: ComputePipeline,

    /// Bind group layout.
    bind_group_layout: BindGroupLayout,

    /// Uniform buffer for culling parameters.
    uniform_buffer: Buffer,

    /// Buffer containing all object data.
    object_buffer: Buffer,

    /// Buffer containing mesh descriptors.
    mesh_descriptor_buffer: Buffer,

    /// Output buffer for indirect draw commands.
    draw_command_buffer: Buffer,

    /// Atomic counter for number of visible objects.
    draw_count_buffer: Buffer,

    /// Output buffer for visible object indices.
    visible_indices_buffer: Buffer,

    /// Current bind group (recreated when buffers change).
    bind_group: BindGroup,

    /// Current number of objects in the object buffer.
    object_count: u32,

    /// Current number of mesh descriptors.
    mesh_count: u32,
}

impl GpuCullingPipeline {
    /// Creates a new GPU culling pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `config` - Configuration for buffer sizes
    ///
    /// # Returns
    ///
    /// A new `GpuCullingPipeline` ready for use.
    #[must_use]
    pub fn new(device: &Device, config: CullingConfig) -> Self {
        // Create shader module
        let shader_module = shader::create_shader_module(device, GPU_CULL_SHADER, "GPU Cull");

        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("GPU Cull Bind Group Layout"),
            entries: &[
                // Binding 0: Uniforms
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 1: Object data (read-only storage)
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 2: Mesh descriptors (read-only storage)
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 3: Draw commands (read-write storage)
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 4: Draw count (read-write storage with atomic)
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Binding 5: Visible indices (read-write storage)
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("GPU Cull Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Create compute pipeline
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("GPU Cull Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader_module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });

        // Create buffers
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Cull Uniform Buffer"),
            size: std::mem::size_of::<CullUniforms>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let object_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Cull Object Buffer"),
            size: (config.max_objects as usize * std::mem::size_of::<ObjectData>()) as u64,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mesh_descriptor_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Cull Mesh Descriptor Buffer"),
            size: (config.max_meshes as usize * std::mem::size_of::<MeshDescriptor>()) as u64,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let draw_command_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Cull Draw Command Buffer"),
            size: (config.max_objects as usize * std::mem::size_of::<DrawIndexedIndirect>()) as u64,
            usage: BufferUsages::STORAGE | BufferUsages::INDIRECT,
            mapped_at_creation: false,
        });

        let draw_count_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Cull Draw Count Buffer"),
            size: std::mem::size_of::<u32>() as u64,
            usage: BufferUsages::STORAGE | BufferUsages::INDIRECT | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let visible_indices_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU Cull Visible Indices Buffer"),
            size: (config.max_objects as usize * std::mem::size_of::<u32>()) as u64,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        // Create initial bind group
        let bind_group = Self::create_bind_group(
            device,
            &bind_group_layout,
            &uniform_buffer,
            &object_buffer,
            &mesh_descriptor_buffer,
            &draw_command_buffer,
            &draw_count_buffer,
            &visible_indices_buffer,
        );

        Self {
            config,
            pipeline,
            bind_group_layout,
            uniform_buffer,
            object_buffer,
            mesh_descriptor_buffer,
            draw_command_buffer,
            draw_count_buffer,
            visible_indices_buffer,
            bind_group,
            object_count: 0,
            mesh_count: 0,
        }
    }

    /// Creates a bind group for the culling pipeline.
    fn create_bind_group(
        device: &Device,
        layout: &BindGroupLayout,
        uniform_buffer: &Buffer,
        object_buffer: &Buffer,
        mesh_descriptor_buffer: &Buffer,
        draw_command_buffer: &Buffer,
        draw_count_buffer: &Buffer,
        visible_indices_buffer: &Buffer,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("GPU Cull Bind Group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: object_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: mesh_descriptor_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: draw_command_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: draw_count_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: visible_indices_buffer.as_entire_binding(),
                },
            ],
        })
    }

    /// Updates the object data buffer.
    ///
    /// # Arguments
    ///
    /// * `queue` - The WebGPU queue
    /// * `objects` - Slice of object data to upload
    ///
    /// # Panics
    ///
    /// Panics if the number of objects exceeds `max_objects`.
    pub fn update_objects(&mut self, queue: &Queue, objects: &[ObjectData]) {
        assert!(
            objects.len() <= self.config.max_objects as usize,
            "Too many objects: {} > {}",
            objects.len(),
            self.config.max_objects
        );

        self.object_count = objects.len() as u32;
        queue.write_buffer(&self.object_buffer, 0, bytemuck::cast_slice(objects));
    }

    /// Updates the mesh descriptor buffer.
    ///
    /// # Arguments
    ///
    /// * `queue` - The WebGPU queue
    /// * `meshes` - Slice of mesh descriptors to upload
    ///
    /// # Panics
    ///
    /// Panics if the number of meshes exceeds `max_meshes`.
    pub fn update_meshes(&mut self, queue: &Queue, meshes: &[MeshDescriptor]) {
        assert!(
            meshes.len() <= self.config.max_meshes as usize,
            "Too many meshes: {} > {}",
            meshes.len(),
            self.config.max_meshes
        );

        self.mesh_count = meshes.len() as u32;
        queue.write_buffer(
            &self.mesh_descriptor_buffer,
            0,
            bytemuck::cast_slice(meshes),
        );
    }

    /// Performs GPU frustum culling.
    ///
    /// This dispatches a compute shader that tests all objects against
    /// the frustum and writes draw commands for visible objects.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `encoder` - Command encoder to record commands to
    /// * `queue` - The WebGPU queue for buffer uploads
    /// * `frustum` - The view frustum to cull against
    /// * `camera_position` - Camera position in world space
    ///
    /// # Post-conditions
    ///
    /// After calling this method:
    /// - `draw_command_buffer()` contains indirect draw commands for visible objects
    /// - `draw_count_buffer()` contains the number of visible objects
    /// - `visible_indices_buffer()` contains indices of visible objects
    pub fn cull(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &Queue,
        frustum: &Frustum,
        camera_position: Vec3,
    ) {
        // Skip if no objects
        if self.object_count == 0 {
            return;
        }

        // Update uniforms
        let uniforms = CullUniforms::new(frustum, camera_position, self.object_count);
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        // Reset draw count to 0
        queue.write_buffer(&self.draw_count_buffer, 0, bytemuck::bytes_of(&0u32));

        // Begin compute pass
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("GPU Cull Pass"),
            timestamp_writes: None,
        });

        compute_pass.set_pipeline(&self.pipeline);
        compute_pass.set_bind_group(0, &self.bind_group, &[]);

        // Dispatch workgroups
        let workgroup_count = self.object_count.div_ceil(WORKGROUP_SIZE);
        compute_pass.dispatch_workgroups(workgroup_count, 1, 1);
    }

    /// Returns the draw command buffer for indirect rendering.
    ///
    /// This buffer contains `DrawIndexedIndirect` commands for all visible
    /// objects after calling `cull()`.
    #[inline]
    #[must_use]
    pub fn draw_command_buffer(&self) -> &Buffer {
        &self.draw_command_buffer
    }

    /// Returns the draw count buffer.
    ///
    /// This buffer contains a single u32 with the number of visible objects.
    /// Can be used with `multi_draw_indexed_indirect_count` if supported.
    #[inline]
    #[must_use]
    pub fn draw_count_buffer(&self) -> &Buffer {
        &self.draw_count_buffer
    }

    /// Returns the visible indices buffer.
    ///
    /// This buffer contains the object indices of all visible objects,
    /// useful for instanced rendering or material batching.
    #[inline]
    #[must_use]
    pub fn visible_indices_buffer(&self) -> &Buffer {
        &self.visible_indices_buffer
    }

    /// Returns the current number of objects.
    #[inline]
    #[must_use]
    pub fn object_count(&self) -> u32 {
        self.object_count
    }

    /// Returns the current number of mesh descriptors.
    #[inline]
    #[must_use]
    pub fn mesh_count(&self) -> u32 {
        self.mesh_count
    }

    /// Returns the maximum number of objects that can be processed.
    #[inline]
    #[must_use]
    pub fn max_objects(&self) -> u32 {
        self.config.max_objects
    }

    /// Returns the maximum number of mesh descriptors.
    #[inline]
    #[must_use]
    pub fn max_meshes(&self) -> u32 {
        self.config.max_meshes
    }

    /// Returns the bind group layout for custom integrations.
    #[inline]
    #[must_use]
    pub fn bind_group_layout(&self) -> &BindGroupLayout {
        &self.bind_group_layout
    }

    /// Returns the configuration.
    #[inline]
    #[must_use]
    pub fn config(&self) -> &CullingConfig {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_object_data_size() {
        // Ensure ObjectData is correctly sized for GPU alignment
        assert_eq!(
            std::mem::size_of::<ObjectData>(),
            64 + 16 + 16, // mat4 (64) + vec4 (16) + 4*u32 (16)
            "ObjectData should be 96 bytes"
        );
    }

    #[test]
    fn test_mesh_descriptor_size() {
        // Ensure MeshDescriptor is correctly sized
        assert_eq!(
            std::mem::size_of::<MeshDescriptor>(),
            16,
            "MeshDescriptor should be 16 bytes"
        );
    }

    #[test]
    fn test_draw_indexed_indirect_size() {
        // Ensure DrawIndexedIndirect matches wgpu layout
        assert_eq!(
            std::mem::size_of::<DrawIndexedIndirect>(),
            20,
            "DrawIndexedIndirect should be 20 bytes"
        );
    }

    #[test]
    fn test_cull_uniforms_size() {
        // Ensure CullUniforms is correctly sized
        assert_eq!(
            std::mem::size_of::<CullUniforms>(),
            6 * 16 + 16, // 6 planes (96) + camera_pos + object_count (16)
            "CullUniforms should be 112 bytes"
        );
    }

    #[test]
    fn test_object_data_flags() {
        let mut obj = ObjectData::default();

        // Initially disabled
        assert!(!obj.is_enabled());

        // Enable
        obj.set_enabled(true);
        assert!(obj.is_enabled());

        // Disable
        obj.set_enabled(false);
        assert!(!obj.is_enabled());
    }

    #[test]
    fn test_object_data_new() {
        let obj = ObjectData::new(Mat4::IDENTITY, Vec3::ZERO, 1.0, 0, 0);

        assert!(obj.is_enabled());
        assert_eq!(obj.bounding_radius(), 1.0);
    }

    #[test]
    fn test_mesh_descriptor_new() {
        let mesh = MeshDescriptor::new(36, 0, 0);
        assert_eq!(mesh.index_count, 36);
        assert_eq!(mesh.first_index, 0);
        assert_eq!(mesh.base_vertex, 0);
    }

    #[test]
    fn test_cull_uniforms_new() {
        let frustum = Frustum::default();
        let camera_pos = Vec3::new(0.0, 0.0, 5.0);
        let uniforms = CullUniforms::new(&frustum, camera_pos, 100);

        assert_eq!(uniforms.object_count(), 100);
        assert_eq!(uniforms.camera_position[0], camera_pos.x);
        assert_eq!(uniforms.camera_position[1], camera_pos.y);
        assert_eq!(uniforms.camera_position[2], camera_pos.z);
    }

    #[test]
    fn test_culling_config_default() {
        let config = CullingConfig::default();
        assert_eq!(config.max_objects, DEFAULT_MAX_OBJECTS);
        assert_eq!(config.max_meshes, DEFAULT_MAX_MESHES);
    }

    #[test]
    fn test_culling_config_custom() {
        let config = CullingConfig::new(1000, 100);
        assert_eq!(config.max_objects, 1000);
        assert_eq!(config.max_meshes, 100);
    }
}
