// Crate-wide lint configuration for pedantic lints
#![allow(clippy::must_use_candidate)]

//! Asset loading, packaging, and project management for the Vibe engine.
//!
//! This crate provides a complete asset pipeline including source asset loading,
//! binary pack files for distribution, and project configuration management.
//!
//! # Key Features
//!
//! ## Asset Identity
//!
//! Assets are identified by persistent 128-bit GUIDs ([`AssetGuid`]) that remain
//! stable across imports and builds. This enables reliable asset references even
//! when files are renamed or moved.
//!
//! ## Pack Format
//!
//! Binary pack files (`.vpack`) store compressed asset data for efficient runtime
//! loading. Pack files use chunk-based storage with configurable compression
//! (Zstd, LZ4, or uncompressed). Paired index files (`.vidx`) provide O(1) GUID
//! lookups without scanning pack contents.
//!
//! ## Project System
//!
//! Projects are defined by `<name>.vproject` files containing metadata, engine
//! requirements, and path configuration. The [`ProjectDescriptor`] type handles
//! loading and validation.
//!
//! ## Names of assets
//!
//! An asset is named by its path under the [`AssetRoot`], or by its identity, the GUID in
//! its `.vmeta` file, which stays when the two files are moved: see [`IdentityName`].
//!
//! ## `VMeta` Sidecar Files
//!
//! Each source asset has a `.vmeta` companion file storing its GUID, type, and
//! import settings. The editor writes these files, as JSON.
//!
//! ## Asset Registry
//!
//! The [`AssetRegistry`] tracks all project assets, their dependencies, content
//! hashes, and import state. It supports both binary and JSON serialization.
//!
//! ## Asset Loaders
//!
//! Built-in loaders for common formats:
//! - 3D models ([`Model`], read by [`read_model`]); glTF and GLB files by [`GltfLoader`]
//! - Textures: PNG, JPG, WebP ([`TextureLoader`])
//! - HDR environment maps ([`HdrLoader`])
//! - Equirectangular to cubemap conversion ([`equirect_to_cubemap`])
//!
//! # Quick Start
//!
//! ```ignore
//! use vibe_assets::{Packer, PackerConfig, AssetStore, AssetGuid, AssetTypeId};
//!
//! // Pack assets for distribution
//! let packer = Packer::with_defaults();
//! let assets = vec![
//!     (AssetGuid::new(), AssetTypeId::Texture2D, texture_data),
//!     (AssetGuid::new(), AssetTypeId::Mesh, mesh_data),
//! ];
//! let result = packer.build_to_files("game.vpack", "game.vidx", assets)?;
//!
//! // Load assets at runtime
//! let store = AssetStore::open_files("game.vpack", "game.vidx")?;
//! let data = store.load_raw(&some_guid)?;
//! ```
//!
//! # Module Organization
//!
//! | Module | Description |
//! |--------|-------------|
//! | [`pack`] | Binary pack file format (reading/writing) |
//! | [`index`] | Index file for O(1) GUID-to-offset lookup |
//! | [`packer`] | High-level packing tool |
//! | [`store`] | Runtime asset loading from pack+index |
//! | [`project`] | Project descriptor and path resolution |
//! | [`registry`] | Asset database with dependency tracking |
//! | [`vmeta`] | Sidecar metadata files |
//! | [`guid`] | Persistent asset identifiers |
//! | [`IdentityName`] | The name of an asset by its identity |
//! | [`gltf_loader`] | The reader of glTF and GLB files |
//! | [`texture`] | Texture loading |
//! | [`hdr`] | HDR image loading |
//! | [`equirect`] | Equirectangular to cubemap conversion |

// Module declarations
mod asset_folders;
mod encoded_image;
pub mod equirect;
pub mod gltf_loader;
pub mod gpu_texture;
pub mod guid;
mod handle;
pub mod hdr;
mod identities;
pub mod index;
mod load_state;
mod model;
mod names;
pub mod pack;
mod pack_build;
mod pack_read;
pub mod packer;
mod path;
mod picture_settings;
pub mod project;
mod reader;
pub mod registry;
pub mod road;
mod root;
mod sheet;
mod storage;
pub mod store;
pub mod texture;
mod tile_grid;
mod toml_text;
pub mod vmeta;

// Re-exports
pub use asset_folders::each_asset_file;
pub use encoded_image::EncodedImage;
pub use equirect::{equirect_to_cubemap, CubeFace, Cubemap};
pub use gltf_loader::GltfLoader;
pub use guid::AssetGuid;
pub use handle::{AssetId, Handle, HandleUntyped};
pub use hdr::{HdrError, HdrImage, HdrLoader};
pub use identities::{AssetIdentities, IdentityError, IdentityName};
pub use index::{IndexEntry, IndexHeader, IndexReader, IndexWriter, INDEX_MAGIC, INDEX_VERSION};
pub use load_state::LoadState;
pub use model::{
    are_level_sizes, read_model, AlphaMode, ClipTrack, CoordinateStreams, GroundLayer,
    GroundLayers, MeshInModel, MeshPart, Model, ModelClip, ModelError, ModelMaterial, ModelNode,
    ModelTexture, NodeShadow, PlacedMesh, TexturePlacement, TextureSlot, LAYERS_OF_A_SET,
    MIXED_LAYERS, MODEL_FORM_VERSION, POSES_PER_SECOND,
};
pub use names::{AssetNames, NoFile};
pub use pack::{
    ChunkHeader, CodecError, CompressionCodec, PackError, PackHeader, PackReader, PackWriter,
    CHUNK_MAGIC, CHUNK_VERSION, DEFAULT_ALIGNMENT, PACK_MAGIC, PACK_VERSION,
};
pub use pack_build::{
    build_asset_pack, build_asset_pack_files, build_asset_pack_files_of_project, guid_of_name,
    AssetPackError, AssetPackReport, LeftOut,
};
pub use packer::{PackResult, Packer, PackerConfig};
pub use path::{AssetMeta, AssetPath, AssetType, AssetTypeId};
pub use picture_settings::{
    NormalBits, NormalGreen, PictureCompression, PictureSettings, TextureEdges, TextureFilter,
};
pub use project::{
    has_project_file, is_project_file, project_file_in, project_file_name, start_scene_file,
    EditorConfig, EngineRequirements, Project, ProjectDescriptor, ProjectError, ProjectInfo,
    ProjectPaths, ProjectPathsConfig, ResolvedPaths, StartupConfig, TargetConfig, TargetConfigs,
    CURRENT_SCHEMA_VERSION, PROJECT_FILE_ENDING,
};
pub use reader::AssetReader;
pub use registry::{
    AssetRegistry, AssetRegistryEntry, RegistryError, REGISTRY_MAGIC, REGISTRY_VERSION,
};
pub use root::AssetRoot;
pub use sheet::{FrameList, Sheet, SheetError, SheetFrame};
pub use storage::{Assets, StoreVersion};
pub use store::AssetStore;
pub use texture::{Texture, TextureError, TextureFormat, TextureLoader};
pub use tile_grid::{Tile, TileGrid, TileGridError};
pub use toml_text::{read_toml, TomlError};
pub use vmeta::{
    load_or_create_vmeta, load_or_create_vmeta_from_asset_type, vmeta_exists, vmeta_path_for,
    ImportSettings, VMeta, VMetaError, VMETA_EXTENSION, VMETA_SCHEMA_VERSION,
};

/// Version information for the assets crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Compiles the code samples of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
