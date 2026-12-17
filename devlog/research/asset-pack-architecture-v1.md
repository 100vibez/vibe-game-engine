# Asset Pack System - Architecture Document (v1)

> Historical design. Status and filenames below refer to the original proposal. See [current project and pack formats](README.md#earlier-designs) before using it.

**Status:** Implementation-Ready
**Date:** 2026-01-08
**Relates to:** `vibe_asset_pack_spec_v1.md`, `vibe-pack-index-spec-v1.md`

---

## 1. Executive Summary

This document defines the architecture for implementing the v1 asset pack system in vibe-game-engine. The system transforms source assets into optimized, packed binary containers for fast runtime loading, with full project infrastructure support.

**Key Features:**
- Project descriptor (`vibe.project.toml`) for portable projects
- Persistent asset identity via GUIDs (survives rename/move)
- Two-stage pipeline: Import (editor) → Cook (build)
- Binary pack containers with zstd/lz4 compression
- Asset URIs for stable references (`asset://guid/...`)

---

## 2. Project Infrastructure

### 2.1 Project Descriptor (`vibe.project.toml`)

Every Vibe project has a canonical descriptor file:

```toml
schema_version = 1

[project]
name = "MyGame"
id = "7c7f4a8b-3b9c-4e52-9bbd-6f4b1d1d2c86"

[engine]
min_version = "0.6.0"
render_pipeline = "deferred"

[paths]
content_roots = ["Content"]
config_root = "Config"
source_root = "Source"
plugins_root = "Plugins"

[startup]
default_scene = "asset://Scenes/Main.vscene"

[targets.desktop]
enabled = true

[targets.web]
enabled = true

[editor]
auto_import = true
thumbnails = true
```

### 2.2 Project Layout

```
MyGame/
  vibe.project.toml          # Project descriptor (VCS)

  Content/                   # Source assets (VCS)
    Scenes/                  # .vscene (RON/text)
    Prefabs/                 # .vprefab (RON/text)
    Materials/               # .vmat (RON/text)
    Textures/                # .png/.tga/.exr
    Meshes/                  # .gltf/.glb
    Audio/                   # .wav/.ogg
    Shaders/                 # .wgsl

  Config/                    # Settings (VCS)
    default.toml
    platforms/
      windows.toml
      web.toml

  Source/                    # Rust game code (VCS)
  Plugins/                   # Optional plugins (VCS)

  .vibe/                     # Generated (NOT VCS)
    AssetDb/                 # Asset registry
      registry.bin           # Binary (fast load)
      registry.json          # Debug view
    Cache/                   # Import outputs
      textures/<guid>.ktx2
      meshes/<guid>.meshcache
      thumbs/<guid>.png
      shaders/<hash>.bin
    Cooked/<platform>/       # Runtime-ready
      assets.pack
      assets.index
    Logs/
    User/                    # Local prefs, layouts
```

### 2.3 Asset URIs

Assets are referenced using stable URIs:

```
asset://guid/9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1  # Stable (for serialization)
asset://Textures/wood.png                          # Human-readable (for display)
```

URI parsing in `uri.rs`:
```rust
pub enum AssetUri {
    Guid(AssetGuid),
    Path(AssetPath),
}

impl AssetUri {
    pub fn parse(s: &str) -> Result<Self, UriError>;
    pub fn to_string(&self) -> String;
}
```

---

## 3. Two-Stage Pipeline

### 3.1 Import Pipeline (Editor-Time)

Transforms source assets to canonical intermediate formats:

```
Source Asset (Content/)  →  Import Cache (.vibe/Cache/)
────────────────────────────────────────────────────────
textures/wood.png        →  textures/<guid>.ktx2
meshes/player.glb        →  meshes/<guid>.meshcache
audio/music.wav          →  audio/<guid>.opus
shaders/pbr.wgsl         →  shaders/<hash>.spirv
```

Import is triggered by:
- File modification detection (file watcher)
- `.vmeta` import settings change
- Manual "Reimport" command

### 3.2 Cook Pipeline (Build-Time)

Transforms cached assets to platform-specific runtime formats:

```
Import Cache (.vibe/Cache/)  →  Cooked (.vibe/Cooked/<platform>/)
──────────────────────────────────────────────────────────────────
<guid>.ktx2                  →  BC7 (desktop) / ASTC (web)
<guid>.meshcache             →  Quantized vertices, LODs
<guid>.opus                  →  Platform audio format
```

Cook is triggered by:
- "Build" / "Package" command
- CI/CD pipeline
- Platform target change

### 3.3 Data Flow Diagram

```
┌─────────────────────────────────────────────────────────────────┐
│                     EDITOR / BUILD TIME                          │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  Content/                     .vibe/Cache/                       │
│  ├── wood.png                 ├── textures/<guid>.ktx2           │
│  ├── wood.png.vmeta ─────────►├── thumbs/<guid>.png              │
│  ├── player.glb               ├── meshes/<guid>.meshcache        │
│  └── player.glb.vmeta         └── shaders/<hash>.bin             │
│           │                            │                         │
│           │    Import Pipeline         │    Cook Pipeline        │
│           └────────────────────────────┘                         │
│                                        │                         │
│                                        ▼                         │
│                        .vibe/Cooked/<platform>/                  │
│                        ├── assets.pack                           │
│                        └── assets.index                          │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────┐
│                           RUNTIME                                │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  ┌─────────────────┐    ┌─────────────────┐                      │
│  │   AssetStore    │    │   Assets<T>     │                      │
│  │  - load index   │───►│  - typed decode │                      │
│  │  - open pack    │    │  - GPU upload   │                      │
│  └─────────────────┘    └─────────────────┘                      │
│                                                                  │
│  Boot Sequence:                                                  │
│  1. Stage 0: Load bootstrap (splash, UI, boot shaders)           │
│  2. Stage 1: Mount main pack, stream remaining assets            │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

---

## 4. Current State Analysis

### 4.1 Existing vibe-assets Structure

| File | Lines | Purpose |
|------|-------|---------|
| `lib.rs` | 56 | Module exports, placeholder AssetManager |
| `handle.rs` | 224 | AssetId (atomic u64), Handle<T>, HandleUntyped |
| `storage.rs` | 277 | Assets<T> generic storage with LoadState |
| `path.rs` | 231 | AssetPath, AssetType enum, AssetMeta |
| `load_state.rs` | 131 | LoadState enum (NotLoaded/Loading/Loaded/Failed) |
| `texture.rs` | 282 | Texture struct, TextureLoader |
| `gltf_loader.rs` | 479 | GltfScene, GltfLoader |
| `hdr.rs` | 343 | HdrImage, HdrLoader |
| `equirect.rs` | 437 | Equirectangular to cubemap conversion |

### 4.2 Key Gaps

1. **No Project System:** No `vibe.project.toml` or project paths
2. **No Persistent Identity:** `AssetId` uses atomic u64 counter - resets each session
3. **No GUID System:** Assets identified by path, not stable UUID
4. **No .vmeta Sidecar:** No persistent metadata or import settings
5. **No Asset URIs:** No `asset://` scheme for references
6. **No Compression:** zstd/lz4 not available
7. **No Binary Pack Format:** Assets loaded individually from loose files
8. **No Registry:** No AssetDb for tracking assets and dependencies

### 4.3 Existing Patterns to Follow

- `#[repr(C)]` with bytemuck for GPU structs (see `vibe-renderer/src/vertex.rs`)
- `thiserror` for error types
- Static loader methods (`TextureLoader::load_from_bytes()`)
- UUID usage in vibe-scene for entities
- TOML config files in the project

---

## 5. Target Architecture

### 5.1 Module Organization

```
crates/vibe-assets/src/
├── lib.rs                    # Module exports (updated)
│
├── # Existing (to modify)
├── handle.rs                 # AssetId (add from_guid)
├── storage.rs                # Assets<T> (add load_from_store)
├── path.rs                   # AssetPath, AssetType (add AssetTypeId)
├── load_state.rs
├── texture.rs
├── gltf_loader.rs
├── hdr.rs
├── equirect.rs
│
├── # New: Identity & Metadata
├── guid.rs                   # AssetGuid (persistent UUID)
├── vmeta.rs                  # .vmeta sidecar files (enhanced)
├── uri.rs                    # Asset URI parsing (asset://...)
│
├── # New: Project System
├── project/
│   ├── mod.rs
│   ├── descriptor.rs         # vibe.project.toml parsing
│   └── paths.rs              # Project path resolution
│
├── # New: Pack System
├── pack/
│   ├── mod.rs
│   ├── header.rs             # PackHeader, ChunkHeader
│   ├── codec.rs              # CompressionCodec
│   ├── writer.rs             # PackWriter
│   ├── reader.rs             # PackReader
│   └── error.rs              # PackError
│
├── # New: Index System
├── index/
│   ├── mod.rs
│   ├── header.rs             # IndexHeader, IndexEntry
│   ├── writer.rs             # IndexWriter
│   └── reader.rs             # IndexReader
│
├── # New: High-Level APIs
├── store.rs                  # AssetStore (runtime pack loader)
├── registry.rs               # AssetRegistry (build-time, .vibe/AssetDb/)
└── packer.rs                 # Packer (pack generation)
```

---

## 6. Core Types

### 6.1 AssetGuid (`guid.rs`)

Persistent 128-bit UUID for asset identity.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(transparent)]
pub struct AssetGuid([u8; 16]);

impl AssetGuid {
    pub const ZERO: Self = Self([0u8; 16]);

    /// Generate new random GUID
    pub fn new() -> Self;

    /// From raw bytes
    pub fn from_bytes(bytes: [u8; 16]) -> Self;

    /// Get raw bytes
    pub fn as_bytes(&self) -> &[u8; 16];

    /// Convert to/from uuid::Uuid
    pub fn from_uuid(uuid: Uuid) -> Self;
    pub fn to_uuid(&self) -> Uuid;
}

// Lexicographic byte ordering for deterministic sorting
impl Ord for AssetGuid { ... }
```

### 6.2 VMeta (`vmeta.rs`) - Enhanced

Sidecar metadata with import settings (TOML format).

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VMeta {
    pub schema_version: u32,
    pub guid: AssetGuid,
    pub source_path: String,
    #[serde(rename = "type")]
    pub asset_type: String,
    #[serde(default)]
    pub import: ImportSettings,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportSettings {
    pub importer: Option<String>,
    // Texture settings
    pub srgb: Option<bool>,
    pub generate_mips: Option<bool>,
    pub compression: Option<String>,  // "bc7", "astc", "etc2"
    // Mesh settings
    pub generate_lods: Option<bool>,
    pub quantize_vertices: Option<bool>,
    // Audio settings
    pub streaming: Option<bool>,
    pub sample_rate: Option<u32>,
}
```

**Example .vmeta file:**
```toml
schema_version = 1
guid = "9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1"
source_path = "Content/Textures/wood.png"
type = "texture2d"

[import]
importer = "texture"
srgb = true
generate_mips = true
compression = "bc7"
```

### 6.3 PackHeader (`pack/header.rs`)

64-byte pack file header.

```rust
pub const PACK_MAGIC: [u8; 8] = *b"VIBEPACK";
pub const PACK_VERSION: u32 = 1;
pub const DEFAULT_ALIGNMENT: u32 = 64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PackHeader {
    pub magic: [u8; 8],          // 8: "VIBEPACK"
    pub version: u32,            // 4: 1
    pub header_size: u32,        // 4: 64
    pub flags: u32,              // 4: Reserved (0)
    pub default_alignment: u32,  // 4: 64
    pub build_id: [u8; 16],      // 16: UUID of this build
    pub index_hash: u64,         // 8: xxhash64 of index file
    pub reserved: [u8; 16],      // 16: Must be 0
}                                // Total: 64 bytes
```

### 6.4 ChunkHeader (`pack/header.rs`)

32-byte per-asset chunk header.

```rust
pub const CHUNK_MAGIC: [u8; 4] = *b"CHNK";
pub const CHUNK_VERSION: u16 = 1;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ChunkHeader {
    pub magic: [u8; 4],          // 4: "CHNK"
    pub chunk_version: u16,      // 2: 1
    pub chunk_type: u16,         // 2: AssetTypeId
    pub codec: u8,               // 1: CompressionCodec
    pub flags: u8,               // 1: ChunkFlags
    pub header_size: u16,        // 2: >= 32
    pub payload_size: u32,       // 4: Compressed size
    pub uncompressed_size: u32,  // 4: Original size
    pub content_hash: u64,       // 8: xxhash64 of uncompressed
    pub reserved: [u8; 4],       // 4: Padding
}                                // Total: 32 bytes
```

### 6.5 IndexHeader (`index/header.rs`)

64-byte index file header.

```rust
pub const INDEX_MAGIC: [u8; 8] = *b"VIBEIDX\0";
pub const INDEX_VERSION: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct IndexHeader {
    pub magic: [u8; 8],          // 8
    pub version: u32,            // 4
    pub entry_count: u32,        // 4
    pub flags: u32,              // 4
    pub build_id: [u8; 16],      // 16
    pub reserved: [u8; 28],      // 28
}                                // Total: 64 bytes
```

### 6.6 IndexEntry (`index/header.rs`)

56-byte per-asset index entry.

```rust
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct IndexEntry {
    pub guid: [u8; 16],          // 16
    pub asset_type: u16,         // 2
    pub variant: u16,            // 2: 0=default, 1=high, 2=low
    pub pack_id: u16,            // 2: 0 for single pack
    pub codec: u8,               // 1
    pub flags: u8,               // 1
    pub offset: u64,             // 8
    pub compressed_size: u32,    // 4
    pub uncompressed_size: u32,  // 4
    pub content_hash: u64,       // 8
    pub reserved: [u8; 8],       // 8
}                                // Total: 56 bytes
```

### 6.7 CompressionCodec (`pack/codec.rs`)

```rust
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CompressionCodec {
    #[default]
    None = 0,
    Zstd = 1,
    Lz4 = 2,
}

impl CompressionCodec {
    pub fn compress(&self, data: &[u8]) -> Result<Vec<u8>, CodecError>;
    pub fn decompress(&self, data: &[u8], expected_size: usize) -> Result<Vec<u8>, CodecError>;
    pub fn compress_with_level(&self, data: &[u8], level: i32) -> Result<Vec<u8>, CodecError>;
}
```

### 6.8 AssetTypeId (`path.rs`)

Stable numeric identifiers for asset types.

```rust
/// Numeric asset type for pack format. NEVER reorder - only append.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AssetTypeId {
    #[default]
    Unknown = 0,
    Texture2D = 1,
    TextureCube = 2,
    Mesh = 3,
    Material = 4,
    Shader = 5,
    Audio = 6,
    Scene = 7,
    Prefab = 8,
    Animation = 9,
    BufferBlob = 10,
}

impl From<AssetType> for AssetTypeId { ... }
impl From<AssetTypeId> for AssetType { ... }
```

---

## 7. High-Level APIs

### 7.1 ProjectDescriptor (`project/descriptor.rs`)

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDescriptor {
    pub schema_version: u32,
    pub project: ProjectInfo,
    pub engine: EngineRequirements,
    pub paths: ProjectPaths,
    pub startup: StartupConfig,
    #[serde(default)]
    pub targets: TargetConfigs,
    #[serde(default)]
    pub editor: EditorConfig,
}

impl ProjectDescriptor {
    pub fn load(path: &Path) -> Result<Self, ProjectError>;
    pub fn save(&self, path: &Path) -> Result<(), ProjectError>;
    pub fn find_in_directory(dir: &Path) -> Option<PathBuf>;
}
```

### 7.2 AssetRegistry (`registry.rs`)

Build-time asset database stored in `.vibe/AssetDb/`.

```rust
pub struct AssetRegistry {
    assets: HashMap<AssetGuid, AssetRegistryEntry>,
    path_to_guid: HashMap<AssetPath, AssetGuid>,
}

pub struct AssetRegistryEntry {
    pub guid: AssetGuid,
    pub path: AssetPath,
    pub asset_type: AssetTypeId,
    pub source_hash: u64,
    pub import_settings_hash: u64,
    pub dependencies: Vec<AssetGuid>,
    pub cooked_variants: Vec<String>,  // "windows.bc7", "web.astc"
    pub last_import_time: u64,
    pub tool_version: String,
}

impl AssetRegistry {
    pub fn new() -> Self;
    pub fn load(path: &Path) -> Result<Self, RegistryError>;
    pub fn save(&self, path: &Path) -> Result<(), RegistryError>;
    pub fn save_debug_json(&self, path: &Path) -> Result<(), RegistryError>;
    pub fn scan_directory(&mut self, root: &Path) -> Result<ScanResult, RegistryError>;
    pub fn ensure_guid(&mut self, path: &AssetPath) -> AssetGuid;
    pub fn resolve_closure(&self, roots: &[AssetGuid]) -> HashSet<AssetGuid>;
}
```

### 7.3 Packer (`packer.rs`)

High-level pack generation.

```rust
pub struct PackerConfig {
    pub platform: String,
    pub default_codec: CompressionCodec,
    pub alignment: u32,
    pub boot_assets: Vec<AssetGuid>,
}

pub struct Packer {
    registry: AssetRegistry,
    config: PackerConfig,
}

pub struct PackResult {
    pub pack_path: PathBuf,
    pub index_path: PathBuf,
    pub build_id: Uuid,
    pub asset_count: usize,
    pub total_size: u64,
    pub compressed_size: u64,
}

impl Packer {
    pub fn new(registry: AssetRegistry, config: PackerConfig) -> Self;
    pub fn build(&self, output_dir: &Path, roots: &[AssetGuid]) -> Result<PackResult, PackerError>;
}
```

### 7.4 AssetStore (`store.rs`)

Runtime pack-based asset loading.

```rust
pub struct AssetStore {
    index: HashMap<AssetGuid, IndexEntry>,
    pack_file: BufReader<File>,
    pack_header: PackHeader,
    guid_to_id: HashMap<AssetGuid, AssetId>,
}

impl AssetStore {
    pub fn open(pack_path: &Path, index_path: &Path) -> Result<Self, PackError>;
    pub fn load_raw(&mut self, guid: AssetGuid) -> Result<Vec<u8>, PackError>;
    pub fn contains(&self, guid: AssetGuid) -> bool;
    pub fn get_entry(&self, guid: AssetGuid) -> Option<&IndexEntry>;
    pub fn guids(&self) -> impl Iterator<Item = AssetGuid> + '_;
    pub fn asset_count(&self) -> usize;
}
```

---

## 8. Integration Points

### 8.1 AssetId Extension (`handle.rs`)

```rust
impl AssetId {
    /// Creates an AssetId from a persistent GUID.
    /// Uses deterministic hash for consistency.
    pub fn from_guid(guid: AssetGuid) -> Self {
        let hash = xxhash_rust::xxh64::xxh64(guid.as_bytes(), 0);
        Self::new(hash)
    }
}
```

### 8.2 Assets<T> Extension (`storage.rs`)

```rust
impl<T> Assets<T> {
    /// Load asset from pack store using a typed loader.
    pub fn load_from_store<L>(
        &mut self,
        store: &mut AssetStore,
        guid: AssetGuid,
        loader: &L,
    ) -> Result<Handle<T>, LoadError>
    where
        L: AssetLoader<T>,
    {
        let raw = store.load_raw(guid)?;
        let asset = loader.load_from_bytes(&raw)?;
        let id = AssetId::from_guid(guid);
        self.insert_with_id(id, asset);
        Ok(Handle::new(id))
    }
}
```

### 8.3 AssetLoader Trait

```rust
pub trait AssetLoader<T> {
    type Error: std::error::Error;
    fn load_from_bytes(&self, bytes: &[u8]) -> Result<T, Self::Error>;
}

// Implement for existing loaders
impl AssetLoader<Texture> for TextureLoader { ... }
impl AssetLoader<GltfScene> for GltfLoader { ... }
impl AssetLoader<HdrImage> for HdrLoader { ... }
```

---

## 9. Error Handling

### 9.1 PackError (`pack/error.rs`)

```rust
#[derive(Debug, Error)]
pub enum PackError {
    #[error("Invalid pack magic: expected VIBEPACK")]
    InvalidMagic,

    #[error("Unsupported pack version: {0}")]
    UnsupportedVersion(u32),

    #[error("Index hash mismatch: expected {expected:016x}, got {actual:016x}")]
    IndexHashMismatch { expected: u64, actual: u64 },

    #[error("Build ID mismatch between pack and index")]
    BuildIdMismatch,

    #[error("Asset not found: {0}")]
    AssetNotFound(AssetGuid),

    #[error("Invalid chunk at offset {offset}: {message}")]
    InvalidChunk { offset: u64, message: String },

    #[error("Decompression failed: {0}")]
    DecompressionFailed(String),

    #[error("Content hash mismatch for {guid}")]
    ContentHashMismatch { guid: AssetGuid },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}
```

---

## 10. Dependencies

### 10.1 New Workspace Dependencies

```toml
# Cargo.toml (workspace root)
[workspace.dependencies]
xxhash-rust = { version = "0.8", features = ["xxh64"] }
zstd = "0.13"
lz4_flex = "0.11"
bitflags = "2.4"
memmap2 = "0.9"
```

### 10.2 vibe-assets Dependencies

```toml
# crates/vibe-assets/Cargo.toml
[dependencies]
# Existing
# the ECS library, from the workspace
glam.workspace = true
gltf.workspace = true
image.workspace = true
log.workspace = true
thiserror.workspace = true
serde.workspace = true
serde_json.workspace = true
uuid.workspace = true
urlencoding = "2.1"

# New
bytemuck = { workspace = true }
xxhash-rust = { workspace = true }
zstd = { workspace = true }
lz4_flex = { workspace = true }
bitflags = { workspace = true }
toml = { workspace = true }
memmap2 = { workspace = true, optional = true }

[features]
default = []
mmap = ["dep:memmap2"]
```

---

## 11. Testing Strategy

### 11.1 Unit Tests

- Struct sizes match specification
- Bytemuck Pod/Zeroable compatibility
- Compression roundtrips
- GUID ordering and equality
- Header serialization/deserialization
- URI parsing

### 11.2 Integration Tests

- Project descriptor loading
- Full pack generation from test assets
- Pack loading and asset retrieval
- Deterministic output verification
- Corruption detection

### 11.3 Test Fixtures

Create test assets in `crates/vibe-assets/tests/fixtures/`:
- `test.project.toml` - Sample project descriptor
- Small PNG texture with `.vmeta`
- Simple GLTF mesh with `.vmeta`
- Audio sample with `.vmeta`

---

## 12. Two-Stage Boot (Runtime)

### 12.1 Stage 0: Bootstrap

Load minimal assets for first frame:
- Splash screen texture
- Boot UI font
- Essential shaders
- Boot scene

### 12.2 Stage 1: Main

Mount full pack and stream:
- Index remaining assets into registry
- Stream assets on demand
- Background loading for non-critical assets

### 12.3 Implementation

```rust
impl AssetStore {
    /// Load bootstrap assets synchronously
    pub fn load_bootstrap(&mut self, boot_guids: &[AssetGuid]) -> Result<(), PackError> {
        for guid in boot_guids {
            self.preload(*guid)?;
        }
        Ok(())
    }

    /// Check if asset is already loaded
    pub fn is_loaded(&self, guid: AssetGuid) -> bool;
}
```

---

## 13. Future Considerations (v2+)

- Multiple pack files (DLC, streaming chunks)
- Subresource streaming (mips, LODs)
- Dependency table for prefetch (`assets.deps`)
- Encrypted/signed packs
- Delta patching
- Variant key hashing (replace u16 with u64 hash)
