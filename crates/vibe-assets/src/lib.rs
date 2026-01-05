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

// Asset loading code commonly uses these patterns
#![allow(
    clippy::float_cmp,                      // comparing to 0.0/1.0 for defaults
    clippy::cast_possible_truncation,       // size conversions for images
    clippy::cast_precision_loss,            // dimension calculations
    clippy::missing_errors_doc,             // error types are self-explanatory
    clippy::missing_panics_doc,             // internal panics documented via expect()
    clippy::must_use_candidate              // not all returns need #[must_use]
)]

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
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Default for AssetManager {
    fn default() -> Self {
        Self::new()
    }
}
