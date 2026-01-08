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
pub mod guid;
mod handle;
pub mod hdr;
pub mod index;
mod load_state;
pub mod pack;
pub mod packer;
mod path;
pub mod project;
pub mod registry;
mod storage;
pub mod store;
pub mod texture;
mod uri;
pub mod vmeta;

// Re-exports
pub use equirect::{equirect_to_cubemap, CubeFace, Cubemap};
pub use gltf_loader::{
    GltfError, GltfLoader, GltfMaterial, GltfMesh, GltfPrimitive, GltfScene, GltfTexture,
};
pub use guid::AssetGuid;
pub use handle::{AssetId, Handle, HandleUntyped};
pub use hdr::{HdrError, HdrImage, HdrLoader};
pub use index::{IndexEntry, IndexHeader, IndexReader, IndexWriter, INDEX_MAGIC, INDEX_VERSION};
pub use load_state::LoadState;
pub use pack::{
    ChunkHeader, CodecError, CompressionCodec, PackError, PackHeader, PackReader, PackWriter,
    CHUNK_MAGIC, CHUNK_VERSION, DEFAULT_ALIGNMENT, PACK_MAGIC, PACK_VERSION,
};
pub use packer::{PackResult, Packer, PackerConfig};
pub use path::{AssetMeta, AssetPath, AssetType, AssetTypeId};
pub use project::{
    EditorConfig, EngineRequirements, ProjectDescriptor, ProjectError, ProjectInfo, ProjectPaths,
    ProjectPathsConfig, ResolvedPaths, StartupConfig, TargetConfig, TargetConfigs,
    CURRENT_SCHEMA_VERSION, PROJECT_FILE_NAME,
};
pub use registry::{
    AssetRegistry, AssetRegistryEntry, RegistryError, REGISTRY_MAGIC, REGISTRY_VERSION,
};
pub use storage::Assets;
pub use store::AssetStore;
pub use texture::{Texture, TextureError, TextureFormat, TextureLoader};
pub use uri::{AssetUri, UriError, ASSET_URI_SCHEME};
pub use vmeta::{
    load_or_create_vmeta, load_or_create_vmeta_from_asset_type, vmeta_exists, vmeta_path_for,
    ImportSettings, VMeta, VMetaError, VMETA_EXTENSION, VMETA_SCHEMA_VERSION,
};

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
