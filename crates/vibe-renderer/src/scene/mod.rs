//! GPU Scene - Persistent scene buffers for efficient GPU-driven rendering.
//!
//! This module provides a GPU-side scene representation with persistent buffers
//! for objects, materials, and merged meshes. It enables efficient incremental
//! updates and GPU-driven rendering techniques.
//!
//! # Architecture
//!
//! The GPU scene consists of several components:
//!
//! - [`ObjectData`] - Per-object transform data (model matrix, normal matrix)
//! - [`ObjectMetadata`] - Per-object metadata (bounding sphere, mesh/material IDs)
//! - [`MaterialData`] - GPU-side material properties
//! - [`MergedMeshBuffer`] - Concatenated vertex/index buffers for all meshes
//! - [`GpuScene`] - Main scene manager coordinating all GPU resources
//!
//! # ID Types
//!
//! Strongly-typed IDs are used to prevent mixing up different resource types:
//!
//! - [`ObjectId`] - Identifies an object instance in the scene
//! - [`MeshId`] - Identifies a mesh allocation in the merged buffer
//! - [`MaterialId`] - Identifies a material in the material buffer
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::scene::{GpuScene, ObjectData, MaterialData};
//! use glam::Mat4;
//!
//! // Create a GPU scene
//! let mut gpu_scene = GpuScene::new(&device);
//!
//! // Add a mesh
//! let mesh_id = gpu_scene.add_mesh(&device, &mesh_data);
//!
//! // Add a material
//! let material_id = gpu_scene.add_material(&device, &material_data);
//!
//! // Add an object
//! let object_id = gpu_scene.add_object(mesh_id, material_id, Mat4::IDENTITY);
//!
//! // Update transform
//! gpu_scene.update_transform(object_id, new_transform);
//!
//! // Flush changes to GPU
//! gpu_scene.flush_updates(&queue);
//! ```

mod gpu_scene;
mod material_data;
mod mesh_buffer;
mod object_data;

pub use gpu_scene::GpuScene;
pub use material_data::MaterialData;
pub use mesh_buffer::{MergedMeshBuffer, MeshAllocation};
pub use object_data::{ObjectData, ObjectMetadata};

use std::fmt;

/// Unique identifier for an object in the GPU scene.
///
/// Objects represent individual renderable instances with their own transform,
/// mesh reference, and material reference.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectId(pub(crate) u32);

impl ObjectId {
    /// Creates a new object ID from a raw index.
    #[inline]
    #[must_use]
    pub fn new(index: u32) -> Self {
        Self(index)
    }

    /// Returns the raw index value.
    #[inline]
    #[must_use]
    pub fn index(self) -> u32 {
        self.0
    }
}

impl fmt::Debug for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ObjectId({})", self.0)
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Unique identifier for a mesh allocation in the merged mesh buffer.
///
/// Meshes are stored in a single concatenated buffer. A `MeshId` refers to
/// a specific allocation within that buffer.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshId(pub(crate) u32);

impl MeshId {
    /// Creates a new mesh ID from a raw index.
    #[inline]
    #[must_use]
    pub fn new(index: u32) -> Self {
        Self(index)
    }

    /// Returns the raw index value.
    #[inline]
    #[must_use]
    pub fn index(self) -> u32 {
        self.0
    }
}

impl fmt::Debug for MeshId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MeshId({})", self.0)
    }
}

impl fmt::Display for MeshId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Unique identifier for a material in the GPU scene.
///
/// Materials are stored in a storage buffer. A `MaterialId` refers to
/// a specific entry in that buffer.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialId(pub(crate) u32);

impl MaterialId {
    /// Creates a new material ID from a raw index.
    #[inline]
    #[must_use]
    pub fn new(index: u32) -> Self {
        Self(index)
    }

    /// Returns the raw index value.
    #[inline]
    #[must_use]
    pub fn index(self) -> u32 {
        self.0
    }
}

impl fmt::Debug for MaterialId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MaterialId({})", self.0)
    }
}

impl fmt::Display for MaterialId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Default initial capacity for object buffers.
pub const DEFAULT_OBJECT_CAPACITY: u32 = 1024;

/// Default initial capacity for material buffers.
pub const DEFAULT_MATERIAL_CAPACITY: u32 = 256;

/// Default initial capacity for vertex buffers (in vertices).
pub const DEFAULT_VERTEX_CAPACITY: u32 = 65536;

/// Default initial capacity for index buffers (in indices).
pub const DEFAULT_INDEX_CAPACITY: u32 = 262144;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_object_id() {
        let id = ObjectId::new(42);
        assert_eq!(id.index(), 42);
        assert_eq!(format!("{:?}", id), "ObjectId(42)");
        assert_eq!(format!("{}", id), "42");
    }

    #[test]
    fn test_mesh_id() {
        let id = MeshId::new(10);
        assert_eq!(id.index(), 10);
        assert_eq!(format!("{:?}", id), "MeshId(10)");
    }

    #[test]
    fn test_material_id() {
        let id = MaterialId::new(5);
        assert_eq!(id.index(), 5);
        assert_eq!(format!("{:?}", id), "MaterialId(5)");
    }

    #[test]
    fn test_id_equality() {
        let id1 = ObjectId::new(1);
        let id2 = ObjectId::new(1);
        let id3 = ObjectId::new(2);

        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
    }

    #[test]
    fn test_id_hash() {
        use std::collections::HashSet;

        let mut set = HashSet::new();
        set.insert(ObjectId::new(1));
        set.insert(ObjectId::new(2));
        set.insert(ObjectId::new(1)); // Duplicate

        assert_eq!(set.len(), 2);
    }
}
