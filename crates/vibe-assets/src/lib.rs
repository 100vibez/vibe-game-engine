//! Asset loading and management for Vibe.
//!
//! This crate provides asset pipeline functionality including:
//! - GLTF/GLB 3D model loading
//! - Texture loading (PNG, JPG, WebP)
//! - HDR environment map loading
//! - Equirectangular to cubemap conversion
//! - Audio clip loading
//! - Asset handle system with reference counting
//! - Async asset loading
//! - Asset caching and hot-reloading

// Module declarations
pub mod equirect;
pub mod gltf_loader;
mod handle;
pub mod hdr;
mod load_state;
mod path;
mod storage;
pub mod texture;

// Placeholder module declarations (to be implemented)
// mod loader;
// mod cache;

// Re-exports
pub use equirect::{equirect_to_cubemap, CubeFace, Cubemap};
pub use gltf_loader::{
    GltfError, GltfLoader, GltfMaterial, GltfMesh, GltfPrimitive, GltfScene, GltfTexture,
};
pub use handle::{AssetId, Handle, HandleUntyped};
pub use hdr::{HdrError, HdrImage, HdrLoader};
pub use load_state::LoadState;
pub use path::{AssetMeta, AssetPath, AssetType};
pub use storage::Assets;
pub use texture::{Texture, TextureError, TextureFormat, TextureLoader};

/// Version information for the assets crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Placeholder struct to ensure the crate compiles.
pub struct AssetManager;

impl AssetManager {
    /// Creates a new asset manager instance.
    pub fn new() -> Self {
        Self
    }
}

impl Default for AssetManager {
    fn default() -> Self {
        Self::new()
    }
}
