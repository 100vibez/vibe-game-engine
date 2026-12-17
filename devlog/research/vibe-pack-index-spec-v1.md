# Vibe Engine – Asset Pack (`.pack`) & Index (`.index`) Specification (v1)

> Historical design. Status and filenames below refer to the original proposal. See [current project and pack formats](README.md#earlier-designs) before using it.

**Status:** Draft v1 (implementation-ready)  
**Audience:** Engine & Tools developers  
**Purpose:** Define the shipped asset container format and build/runtime workflows.

---

## 1. Goals

1. **Fast runtime loading** with minimal file I/O overhead.
2. **Deterministic builds** (same inputs → same pack layout) to enable caching and reproducibility.
3. **Cross-platform friendly**, including Web (avoid many small requests/files).
4. **Incremental cooking** and rebuild avoidance via content hashing.
5. **Forward-compatible format** with versioning and extensible headers.

Non-goals for v1 (can be added later):
- Delta patching / chunk-level patch manifests
- Fine-grained subresource streaming (per-mip / per-LOD chunks)
- Multi-pack DLC layering (core + per-level + DLC packs)

---

## 2. Terminology

- **Source asset:** Original file in `Content/` (e.g., `.png`, `.gltf`, `.wav`).
- **Import cache:** Editor-generated intermediate outputs in `.vibe/Cache/`.
- **Cooked asset:** Platform-ready runtime format in `.vibe/Cooked/<platform>/`.
- **Pack:** Bulk binary container (`assets.pack`) holding cooked asset chunks.
- **Index:** Lookup table (`assets.index`) mapping asset identity → pack offsets/sizes.
- **GUID:** Stable 128-bit ID for an asset (stored in sidecar `.vmeta`).

---

## 3. Output Files and Locations

Per platform output in:

```
.vibe/Cooked/<platform>/
  assets.pack
  assets.index
  # optional (dev only):
  assets.debug.json
```

Recommended VCS rules:
- **Commit:** `Content/`, `Config/`, `Source/`, `Plugins/`, `*.vmeta`
- **Ignore:** `.vibe/` (including Cache, Cooked, Logs, User)

---

## 4. Runtime Model (High Level)

At runtime:
1. Open and read `assets.index` into memory.
2. Validate that it matches `assets.pack` (via `build_id` and `index_hash`).
3. Keep `assets.pack` open (or memory-map it).
4. When an asset is requested (by GUID), lookup its entry and read that byte range.
5. Decompress (if needed) and decode/transcode into runtime objects (GPU resources, ECS scene data, etc.).

Boot strategy (recommended):
- Preload a minimal set of assets (boot scene/UI/shaders) to reach first frame quickly.
- Everything else loads lazily/streamed.

---

## 5. Data Types and Conventions

### 5.1 Endianness
- All numeric fields are **Little Endian**.

### 5.2 GUID
- GUID stored as **16 raw bytes** (UUID bytes).
- Comparison/sorting uses lexicographic byte ordering.

### 5.3 Alignment
- Chunks in `.pack` are aligned to **default_alignment** (recommended: 64 bytes).

### 5.4 Hashing
- v1 uses a fast 64-bit hash (e.g., `xxhash64`) for:
  - `content_hash` (uncompressed payload)
  - `index_hash` (entire index file bytes)

---

## 6. File Format: `assets.pack` (v1)

### 6.1 PackHeader (fixed-size)

> **Note:** Rust representation should use `#[repr(C)]` and explicit padding.

**Size:** 64 bytes (recommended)

| Field | Type | Description |
|------|------|-------------|
| magic | `[u8; 8]` | ASCII `VIBEPACK` |
| version | `u32` | Pack format version (v1 = `1`) |
| header_size | `u32` | Size of this header (bytes) |
| flags | `u32` | Reserved (0 for v1) |
| default_alignment | `u32` | Chunk alignment (e.g., 64) |
| build_id | `[u8; 16]` | UUID of this cook/build |
| index_hash | `u64` | Hash of `assets.index` file contents |
| reserved | `[u8; 20]` | Must be 0 for v1 |

**Validation rules:**
- `magic == "VIBEPACK"`
- `version == 1`
- `header_size >= sizeof(PackHeader)`
- `index_hash` matches hash of loaded `assets.index`

---

### 6.2 Chunk Layout

Pack data region is a sequence of **aligned chunks**. Each chunk begins at an aligned offset and has:

1. `ChunkHeader` (fixed)
2. optional **extra header bytes** (size = `header_size - sizeof(ChunkHeader)`)
3. payload bytes (compressed or raw) of length `payload_size`

#### ChunkHeader (v1)

| Field | Type | Description |
|------|------|-------------|
| magic | `[u8; 4]` | ASCII `CHNK` |
| chunk_version | `u16` | Chunk format version (v1 = `1`) |
| chunk_type | `u16` | AssetType enum |
| codec | `u8` | 0=none, 1=zstd, 2=lz4 |
| flags | `u8` | Bitflags (see below) |
| header_size | `u16` | Total header bytes including extra header |
| payload_size | `u32` | Compressed payload size |
| uncompressed_size | `u32` | Size after decompression |
| content_hash | `u64` | Hash of **uncompressed** payload |

**Chunk flags (v1 suggested):**
- bit 0: `STREAMABLE` (hint only)
- bit 1: `HAS_SUBCHUNKS` (reserved for v2+)
- others: reserved

#### Extra header bytes (optional, asset-type specific)
For v1, extra header bytes are optional and can be `0`.  
Example future use: texture format/mip table, mesh LOD table, etc.

**Validation rules:**
- `magic == "CHNK"`
- `chunk_version == 1`
- `header_size >= sizeof(ChunkHeader)`
- `payload_size` and `uncompressed_size` are sane (non-zero unless type allows empty)
- `content_hash` matches computed hash of uncompressed payload (optional in shipping builds)

---

## 7. File Format: `assets.index` (v1)

### 7.1 IndexHeader (fixed-size)

| Field | Type | Description |
|------|------|-------------|
| magic | `[u8; 8]` | ASCII `VIBEIDX\0` |
| version | `u32` | Index format version (v1 = `1`) |
| entry_count | `u32` | Number of entries |
| flags | `u32` | Reserved (0 for v1) |
| build_id | `[u8; 16]` | Must match pack `build_id` |
| reserved | `[u8; 28]` | Must be 0 for v1 |

### 7.2 IndexEntry (fixed-size)

> v1 index entries avoid strings for speed and compactness.

| Field | Type | Description |
|------|------|-------------|
| guid | `[u8; 16]` | Asset GUID |
| asset_type | `u16` | AssetType enum |
| variant | `u16` | Variant id (0=default, 1=high, 2=low, etc.) |
| pack_id | `u16` | 0 if single pack |
| codec | `u8` | Must match chunk header |
| flags | `u8` | Reserved / hints (preload, streamable) |
| offset | `u64` | Byte offset into `assets.pack` where chunk begins |
| compressed_size | `u32` | Chunk payload size (compressed) |
| uncompressed_size | `u32` | Chunk payload size (uncompressed) |
| content_hash | `u64` | Must match chunk header |

**Validation rules:**
- `magic`, `version` match
- `build_id` matches pack header
- Each entry offset points to a valid `CHNK` header
- Sizes match corresponding chunk header fields

---

## 8. Asset Types and Variants

### 8.1 AssetType (v1 suggestion)
Define as `u16` enum in both cooker and runtime. Example:

- 1: Texture2D
- 2: TextureCube
- 3: Mesh
- 4: Material
- 5: Shader
- 6: Audio
- 7: Scene
- 8: Prefab
- 9: Animation
- 10: BufferBlob / Generic

> **Rule:** Never reorder existing values. Only append.

### 8.2 Variant (v1)
A small `u16` variant id is sufficient for v1.

Common usage:
- `0` = default shipping variant
- `1` = high
- `2` = low
- `10+` reserved for platform-specific overrides if needed

**Later (v2+):** replace with `variant_key_hash: u64` to encode richer platform/quality/format combos.

---

## 9. Generation Pipeline (Cook + Pack)

### 9.1 Inputs
- Asset registry / database (GUIDs, types, dependencies, hashes)
- Roots:
  - `startup.default_scene` is always a root
  - optional “always include” labels (UI, common shaders)
- Cook settings:
  - platform: windows/linux/macos/web/…
  - quality tier
  - texture formats, compression choices
  - tool/cooker version

### 9.2 Deterministic algorithm (required)

1. **Resolve dependency closure**
   - Starting from roots, traverse dependencies from the registry.
   - Produce a set `needed: HashSet<Guid>`.

2. **Cook needed assets**
   - For each GUID, compute  
     `cook_key = hash(source_hash + import_settings_hash + cooker_version + platform_profile)`.
   - If `cook_key` unchanged and cooked output exists, reuse.
   - Else generate cooked payload bytes.

3. **Order assets deterministically**
   - Determine boot group (explicit list) and mark those assets.
   - Sort by:
     - `(is_boot desc, guid asc)`
   - This guarantees stable order across machines.

4. **Write `assets.pack`**
   - Write header placeholder (index_hash = 0).
   - For each asset in sorted order:
     - Align file cursor to `default_alignment`.
     - Record `offset`.
     - Write `ChunkHeader` (+ optional extra header).
     - Write payload bytes.
     - Record `IndexEntry`.

5. **Write `assets.index`**
   - Write `IndexHeader` with `entry_count` and `build_id`.
   - Write all `IndexEntry`s.

6. **Finalize**
   - Compute `index_hash` over full index file bytes.
   - Patch `PackHeader.index_hash`.
   - Optionally verify random samples: entry → chunk header match.

### 9.3 Codec selection (v1)
Recommended defaults:
- Mesh, scene, material blobs: **zstd**
- Textures: often already GPU-compressed (BCn/ASTC/etc) → `none` or light zstd
- Audio: typically already compressed (opus/vorbis) → `none`

---

## 10. Runtime Loading

### 10.1 Startup sequence
1. Read `assets.index` into memory.
2. Validate index header and `build_id`.
3. Open `assets.pack`.
4. Validate pack header `index_hash` matches computed index hash.
5. Build `HashMap<Guid, IndexEntry>` for O(1) lookup.
6. Preload boot set (optional but recommended).

### 10.2 Loading an asset (by GUID)
1. Lookup entry in map.
2. Read chunk header at `offset` and validate (optional in shipping).
3. Read payload bytes range.
4. Decompress if codec != none.
5. Decode/transcode into runtime object.
6. Upload to GPU (textures/buffers) via wgpu staging, on render thread.

### 10.3 IO strategy
Desktop:
- Option A: `mmap` pack for fast slicing.
- Option B: buffered range reads.

Web:
- Prefer a single `.pack` download or HTTP range requests if hosting supports it.
- Packs reduce network request count drastically.

---

## 11. Error Handling & Robustness

Required error cases:
- Wrong magic/version
- Index/build_id mismatch with pack
- Offset out of bounds
- Chunk header mismatch at offset
- Codec unknown or decompression failure
- Hash mismatch (if enabled)

Recommended behavior:
- Fail fast for critical boot assets.
- For non-critical assets, report error and return placeholder asset.

---

## 12. Testing Requirements

### 12.1 Unit tests
- Parse/serialize headers and entries
- Validate alignment and offsets
- Deterministic ordering test: same GUID set → same pack layout
- Decompression correctness

### 12.2 Integration tests
- Cook a small fixture project → produce pack/index
- Load pack at runtime → instantiate scene and render a frame
- Corruption tests:
  - flip bytes in index/pack → validate error paths

---

## 13. Future Extensions (v2+ ideas)

- **Dependency table** (`assets.deps`) for prefetch planning and streaming heuristics
- **Subresource chunks** (mips/LODs) using `HAS_SUBCHUNKS` and extra header tables
- **Multi-pack layering** (`core.pack`, `level01.pack`, `dlc.pack`)
- **Patch manifests** for delta updates
- **Variant key hashing** replacing `variant: u16` with `variant_key_hash: u64`

> v1 headers are designed to be extensible via `header_size` and reserved fields.

---

## 14. Implementation Checklist (v1)

- [ ] Define AssetType enum + stable numeric values
- [ ] Implement `PackHeader`, `ChunkHeader`, `IndexHeader`, `IndexEntry` with `#[repr(C)]`
- [ ] Implement `packer`:
  - dependency closure
  - deterministic ordering
  - write pack + index + finalize index_hash
- [ ] Implement runtime `AssetStore`:
  - load index → map
  - open pack → validate
  - async range reads + decompress
- [ ] Integrate typed decoders (texture/mesh/material/scene/audio)
- [ ] Add tests (unit + integration)
- [ ] Add tooling commands:
  - `vibe cook --platform <p> --profile <profile>`
  - `vibe pack --platform <p>`
  - `vibe verify-pack <path>`

---

## 15. Appendix: Suggested Struct Layouts (Rust)

> Use explicit sizes and padding; do not rely on Rust default layout.

```rust
#[repr(C)]
pub struct PackHeader {
    pub magic: [u8; 8],          // b"VIBEPACK"
    pub version: u32,            // 1
    pub header_size: u32,        // sizeof(PackHeader)
    pub flags: u32,              // 0
    pub default_alignment: u32,  // 64
    pub build_id: [u8; 16],      // UUID bytes
    pub index_hash: u64,         // xxhash64(index bytes)
    pub reserved: [u8; 20],      // 0
}

#[repr(C)]
pub struct ChunkHeader {
    pub magic: [u8; 4],          // b"CHNK"
    pub chunk_version: u16,      // 1
    pub chunk_type: u16,         // AssetType
    pub codec: u8,               // 0/1/2
    pub flags: u8,               // bitflags
    pub header_size: u16,        // >= sizeof(ChunkHeader)
    pub payload_size: u32,       // compressed
    pub uncompressed_size: u32,
    pub content_hash: u64,       // hash of uncompressed
}

#[repr(C)]
pub struct IndexHeader {
    pub magic: [u8; 8],          // b"VIBEIDX\0"
    pub version: u32,            // 1
    pub entry_count: u32,
    pub flags: u32,
    pub build_id: [u8; 16],
    pub reserved: [u8; 28],
}

#[repr(C)]
pub struct IndexEntry {
    pub guid: [u8; 16],
    pub asset_type: u16,
    pub variant: u16,
    pub pack_id: u16,
    pub codec: u8,
    pub flags: u8,
    pub offset: u64,
    pub compressed_size: u32,
    pub uncompressed_size: u32,
    pub content_hash: u64,
}
```

---

**Document history**
- Generated: 2026-01-05
