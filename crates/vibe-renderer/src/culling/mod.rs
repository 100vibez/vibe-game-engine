//! GPU-driven frustum culling for efficient visibility determination.
//!
//! This module provides GPU-accelerated frustum culling using compute shaders.
//! Objects are tested against the view frustum in parallel on the GPU, and
//! visible objects have their draw commands written to an indirect draw buffer.
//!
//! # Overview
//!
//! The culling system consists of:
//! - [`Frustum`] - Frustum planes extracted from a view-projection matrix
//! - [`GpuCullingPipeline`] - Compute pipeline for GPU-driven culling
//! - [`ObjectData`] - Per-object data for culling (transform, bounds)
//! - [`MeshDescriptor`] - Draw parameters for each unique mesh
//!
//! # CPU Frustum Culling
//!
//! For simpler use cases or when GPU culling is not needed, the [`Frustum`]
//! struct provides CPU-side frustum testing:
//!
//! ```ignore
//! use vibe_renderer::culling::Frustum;
//!
//! let view_proj = projection * view;
//! let frustum = Frustum::from_view_proj(&view_proj);
//!
//! // Test objects on CPU
//! for object in &objects {
//!     if frustum.intersects_sphere(object.position, object.radius) {
//!         // Object is visible
//!     }
//! }
//! ```
//!
//! # GPU Frustum Culling
//!
//! For scenes with many objects, GPU culling provides significant performance
//! benefits by parallelizing the culling work:
//!
//! ```ignore
//! use vibe_renderer::culling::{GpuCullingPipeline, CullingConfig, ObjectData, MeshDescriptor};
//!
//! // Create pipeline once
//! let config = CullingConfig::default();
//! let mut pipeline = GpuCullingPipeline::new(&device, config);
//!
//! // Upload mesh descriptors (once, or when meshes change)
//! pipeline.update_meshes(&queue, &mesh_descriptors);
//!
//! // Each frame:
//! // 1. Update object data
//! pipeline.update_objects(&queue, &objects);
//!
//! // 2. Run culling
//! let frustum = Frustum::from_view_proj(&view_proj);
//! pipeline.cull(&device, &mut encoder, &queue, &frustum, camera_position);
//!
//! // 3. Use indirect draw commands
//! render_pass.multi_draw_indexed_indirect(
//!     pipeline.draw_command_buffer(),
//!     0,
//!     pipeline.max_objects(),
//! );
//! ```
//!
//! # Performance Considerations
//!
//! - GPU culling is most beneficial with thousands of objects
//! - For small object counts (< 100), CPU culling may be faster
//! - The pipeline reuses buffers, so object/mesh updates are efficient
//! - Indirect rendering eliminates per-object CPU-GPU synchronization

mod frustum;
mod gpu_cull;

// Re-export all public types
pub use frustum::{Frustum, FrustumPlane, FrustumPlaneIndex};
pub use gpu_cull::{
    CullUniforms, CullingConfig, DrawIndexedIndirect, GpuCullingPipeline, MeshDescriptor,
    ObjectData, DEFAULT_MAX_MESHES, DEFAULT_MAX_OBJECTS, GPU_CULL_SHADER, WORKGROUP_SIZE,
};
