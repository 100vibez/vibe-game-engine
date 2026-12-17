# Asset Pack System - Implementation Roadmap

> Historical design. Status and filenames below refer to the original proposal. See [current project and pack formats](README.md#earlier-designs) before using it.

**Status:** Complete
**Date:** 2026-01-08
**Completed:** 2026-01-08
**Related:** `asset-pack-architecture-v1.md`, `vibe-project-spec.md`

---

## Overview

This roadmap breaks down the asset pack system implementation into parallel tracks and sequential phases. Tasks are organized for maximum parallelization while respecting dependencies.

**Total new files:** 19
**Estimated new code:** ~2500-3000 lines

---

## Phase 0: Project Infrastructure (NEW - Parallelizable)

**Goal:** Establish project descriptor and path system

| Task | File | Description |
|------|------|-------------|
| 0.1 | `project/mod.rs` | Create project module structure |
| 0.2 | `project/descriptor.rs` | Parse `vibe.project.toml` |
| 0.3 | `project/paths.rs` | Resolve Content/, .vibe/, etc. |
| 0.4 | `uri.rs` | Parse `asset://` URIs |
| 0.5 | Tests | Project loading and URI parsing tests |

**Acceptance Criteria:**
- [x] Load and validate `vibe.project.toml`
- [x] Resolve project paths correctly
- [x] Parse both `asset://guid/...` and `asset://path/...` URIs
- [x] Handle missing/invalid project files gracefully

**Can run in parallel with Phase 1.**

---

## Phase 1: Foundation (Parallelizable - 3 tracks)

### Track A: Core Identity & Headers

**Goal:** Implement AssetGuid and all binary header structures

| Task | File | Description |
|------|------|-------------|
| A1 | `guid.rs` | Create AssetGuid type with UUID support |
| A2 | `pack/mod.rs` | Create pack module structure |
| A3 | `pack/header.rs` | Implement PackHeader (64 bytes) |
| A4 | `pack/header.rs` | Implement ChunkHeader (32 bytes) |
| A5 | `index/mod.rs` | Create index module structure |
| A6 | `index/header.rs` | Implement IndexHeader (64 bytes) |
| A7 | `index/header.rs` | Implement IndexEntry (56 bytes) |
| A8 | Tests | Unit tests for all struct sizes and bytemuck |

**Acceptance Criteria:**
- [x] `AssetGuid::new()` generates valid UUIDs
- [x] `size_of::<PackHeader>() == 64`
- [x] `size_of::<ChunkHeader>() == 32`
- [x] `size_of::<IndexHeader>() == 64`
- [x] `size_of::<IndexEntry>() == 56`
- [x] All structs derive Pod + Zeroable

---

### Track B: Compression & Errors

**Goal:** Implement compression codecs and error types

| Task | File | Description |
|------|------|-------------|
| B1 | `Cargo.toml` (workspace) | Add xxhash-rust, zstd, lz4_flex, bitflags, memmap2 |
| B2 | `Cargo.toml` (vibe-assets) | Add new dependencies |
| B3 | `pack/codec.rs` | Implement CompressionCodec enum |
| B4 | `pack/codec.rs` | Implement zstd compress/decompress |
| B5 | `pack/codec.rs` | Implement lz4 compress/decompress |
| B6 | `pack/error.rs` | Implement PackError enum |
| B7 | Tests | Compression roundtrip tests |

**Acceptance Criteria:**
- [x] `cargo check` passes with new deps
- [x] Zstd compression/decompression works
- [x] LZ4 compression/decompression works
- [x] PackError covers all error cases

---

### Track C: Asset Type IDs

**Goal:** Add numeric asset type identifiers

| Task | File | Description |
|------|------|-------------|
| C1 | `path.rs` | Add AssetTypeId enum (u16) |
| C2 | `path.rs` | Implement From<AssetType> for AssetTypeId |
| C3 | `path.rs` | Implement From<AssetTypeId> for AssetType |
| C4 | Tests | AssetTypeId conversion tests |

**Acceptance Criteria:**
- [x] AssetTypeId has stable numeric values
- [x] Bidirectional conversion with AssetType works
- [x] Default is Unknown (0)

---

## Phase 2: VMeta System (Enhanced)

**Depends on:** Phase 1 Track A (AssetGuid)

| Task | File | Description |
|------|------|-------------|
| 2.1 | `vmeta.rs` | Create VMeta struct with schema_version |
| 2.2 | `vmeta.rs` | Create ImportSettings struct |
| 2.3 | `vmeta.rs` | Implement TOML serialization |
| 2.4 | `vmeta.rs` | Implement load() and save() |
| 2.5 | `vmeta.rs` | Implement vmeta_path_for() |
| 2.6 | `vmeta.rs` | Create VMetaError enum |
| 2.7 | Tests | VMeta roundtrip tests |

**Acceptance Criteria:**
- [x] VMeta loads from TOML file
- [x] VMeta saves to TOML file
- [x] Path resolution: `asset.png` → `asset.png.vmeta`
- [x] ImportSettings parsed correctly
- [x] Missing vmeta file returns appropriate error

---

## Phase 3: Registry

**Depends on:** Phase 2 (VMeta)

| Task | File | Description |
|------|------|-------------|
| 3.1 | `registry.rs` | Create AssetRegistry struct |
| 3.2 | `registry.rs` | Create AssetRegistryEntry struct (enhanced) |
| 3.3 | `registry.rs` | Implement scan_directory() |
| 3.4 | `registry.rs` | Implement ensure_guid() |
| 3.5 | `registry.rs` | Implement resolve_closure() |
| 3.6 | `registry.rs` | Implement save() / load() (binary) |
| 3.7 | `registry.rs` | Implement save_debug_json() |
| 3.8 | `registry.rs` | Create RegistryError enum |
| 3.9 | Tests | Directory scan and closure tests |

**Registry Entry Fields:**
- guid
- source_path
- asset_type
- source_hash
- import_settings_hash
- dependencies (GUID list)
- cooked_variants (per platform/quality)
- last_import_time
- tool_version

**Acceptance Criteria:**
- [x] Scans directory and finds all assets
- [x] Creates .vmeta for new assets
- [x] Loads existing .vmeta files
- [x] Resolves transitive dependencies
- [x] Saves/loads binary registry

---

## Phase 4: Pack/Index Writers

**Depends on:** Phase 1 (headers, codec)

### Track D: Pack Writer

| Task | File | Description |
|------|------|-------------|
| D1 | `pack/writer.rs` | Create PackWriter struct |
| D2 | `pack/writer.rs` | Implement write_header() |
| D3 | `pack/writer.rs` | Implement write_chunk() with alignment |
| D4 | `pack/writer.rs` | Implement finalize() (patch index_hash) |
| D5 | Tests | Pack write tests |

### Track E: Index Writer

| Task | File | Description |
|------|------|-------------|
| E1 | `index/writer.rs` | Create IndexWriter struct |
| E2 | `index/writer.rs` | Implement write_header() |
| E3 | `index/writer.rs` | Implement write_entry() |
| E4 | `index/writer.rs` | Implement finalize() |
| E5 | Tests | Index write tests |

**Acceptance Criteria:**
- [x] Pack file has valid header
- [x] Chunks are properly aligned
- [x] Index entries sorted by GUID
- [x] index_hash computed and patched correctly

---

## Phase 5: Pack/Index Readers & AssetStore

**Depends on:** Phase 4 (writers for test data)

### Track F: Pack Reader

| Task | File | Description |
|------|------|-------------|
| F1 | `pack/reader.rs` | Create PackReader struct |
| F2 | `pack/reader.rs` | Implement open() with validation |
| F3 | `pack/reader.rs` | Implement read_chunk_header() |
| F4 | `pack/reader.rs` | Implement read_chunk_payload() |
| F5 | Tests | Pack read tests |

### Track G: Index Reader

| Task | File | Description |
|------|------|-------------|
| G1 | `index/reader.rs` | Create IndexReader struct |
| G2 | `index/reader.rs` | Implement load() into HashMap |
| G3 | `index/reader.rs` | Implement validation |
| G4 | Tests | Index read tests |

### Track H: AssetStore

| Task | File | Description |
|------|------|-------------|
| H1 | `store.rs` | Create AssetStore struct |
| H2 | `store.rs` | Implement open() |
| H3 | `store.rs` | Implement load_raw() |
| H4 | `store.rs` | Implement contains(), get_entry() |
| H5 | Tests | Full roundtrip integration tests |

**Acceptance Criteria:**
- [x] Opens pack/index pair successfully
- [x] Validates build_id match
- [x] Loads and decompresses assets
- [x] Returns appropriate errors for missing assets

---

## Phase 6: Packer Tool

**Depends on:** Phase 3 (registry), Phase 4 (writers)

| Task | File | Description |
|------|------|-------------|
| 6.1 | `packer.rs` | Create PackerConfig struct |
| 6.2 | `packer.rs` | Create Packer struct |
| 6.3 | `packer.rs` | Implement deterministic ordering |
| 6.4 | `packer.rs` | Implement boot asset prioritization |
| 6.5 | `packer.rs` | Implement build() method |
| 6.6 | `packer.rs` | Create PackResult struct |
| 6.7 | Tests | Determinism tests (same input → same output) |
| 6.8 | Tests | Full packing integration tests |

**Acceptance Criteria:**
- [x] Produces deterministic pack files
- [x] Boot assets appear first in pack
- [x] Reports pack statistics

---

## Phase 7: Integration

**Depends on:** All previous phases

| Task | File | Description |
|------|------|-------------|
| 7.1 | `handle.rs` | Add AssetId::from_guid() |
| 7.2 | `storage.rs` | Add insert_with_id() method |
| 7.3 | `storage.rs` | Add load_from_store() method |
| 7.4 | `lib.rs` | Create AssetLoader trait |
| 7.5 | `texture.rs` | Impl AssetLoader for TextureLoader |
| 7.6 | `gltf_loader.rs` | Impl AssetLoader for GltfLoader |
| 7.7 | `hdr.rs` | Impl AssetLoader for HdrLoader |
| 7.8 | `lib.rs` | Update public exports |
| 7.9 | Tests | Integration with existing loaders |

**Acceptance Criteria:**
- [x] AssetId can be derived from AssetGuid
- [x] Assets<T> can load from AssetStore
- [x] Existing loaders implement AssetLoader trait

---

## Phase 8: Documentation & Polish

**Depends on:** All phases complete

| Task | File | Description |
|------|------|-------------|
| 8.1 | All | Add doc comments to public APIs |
| 8.2 | `lib.rs` | Add module-level documentation |
| 8.3 | Examples | Create usage example |
| 8.4 | devlog | Update status files |

---

## Parallel Execution Summary

```
Phase 0 + Phase 1 (All in parallel - 4 tracks):
├── Track 0: project/descriptor.rs, project/paths.rs, uri.rs
├── Track A: guid.rs, pack/header.rs, index/header.rs
├── Track B: Cargo.toml deps, pack/codec.rs, pack/error.rs
└── Track C: path.rs (AssetTypeId)

Phase 2: vmeta.rs (depends on Track A)

Phase 3: registry.rs (depends on Phase 2)

Phase 4 (Parallel - 2 tracks):
├── Track D: pack/writer.rs
└── Track E: index/writer.rs

Phase 5 (Parallel - 3 tracks):
├── Track F: pack/reader.rs
├── Track G: index/reader.rs
└── Track H: store.rs

Phase 6: packer.rs (depends on Phase 3, 4)

Phase 7: Integration (depends on all)

Phase 8: Documentation
```

---

## File Creation Checklist

New files to create:

- [x] `crates/vibe-assets/src/guid.rs`
- [x] `crates/vibe-assets/src/vmeta.rs`
- [x] `crates/vibe-assets/src/uri.rs`
- [x] `crates/vibe-assets/src/project/mod.rs`
- [x] `crates/vibe-assets/src/project/descriptor.rs`
- [x] `crates/vibe-assets/src/project/paths.rs`
- [x] `crates/vibe-assets/src/pack/mod.rs`
- [x] `crates/vibe-assets/src/pack/header.rs`
- [x] `crates/vibe-assets/src/pack/codec.rs`
- [x] `crates/vibe-assets/src/pack/writer.rs`
- [x] `crates/vibe-assets/src/pack/reader.rs`
- [x] `crates/vibe-assets/src/pack/error.rs`
- [x] `crates/vibe-assets/src/index/mod.rs`
- [x] `crates/vibe-assets/src/index/header.rs`
- [x] `crates/vibe-assets/src/index/writer.rs`
- [x] `crates/vibe-assets/src/index/reader.rs`
- [x] `crates/vibe-assets/src/store.rs`
- [x] `crates/vibe-assets/src/registry.rs`
- [x] `crates/vibe-assets/src/packer.rs`

Files to modify:

- [x] `Cargo.toml` (workspace)
- [x] `crates/vibe-assets/Cargo.toml`
- [x] `crates/vibe-assets/src/lib.rs`
- [x] `crates/vibe-assets/src/path.rs`
- [x] `crates/vibe-assets/src/handle.rs`
- [x] `crates/vibe-assets/src/storage.rs`

---

## Testing Checklist

Unit Tests:

- [x] AssetGuid generation and comparison
- [x] PackHeader size and bytemuck
- [x] ChunkHeader size and bytemuck
- [x] IndexHeader size and bytemuck
- [x] IndexEntry size and bytemuck
- [x] Zstd compression roundtrip
- [x] LZ4 compression roundtrip
- [x] AssetTypeId conversions
- [x] VMeta TOML roundtrip
- [x] Asset URI parsing
- [x] Project descriptor parsing

Integration Tests:

- [x] Full pack generation
- [x] Pack loading and asset retrieval
- [x] Deterministic output verification
- [x] Corruption error handling
- [x] Build ID mismatch detection
- [x] Index hash mismatch detection

**Test Results:** 291 tests passing

---

## Commands Reference

```bash
# Run all vibe-assets tests
cargo test -p vibe-assets

# Run specific test
cargo test -p vibe-assets test_pack_header_size

# Check for compilation errors
cargo check -p vibe-assets

# Run clippy
cargo clippy -p vibe-assets

# Format code
cargo fmt -p vibe-assets
```

---

## Dependencies to Add

**Workspace Cargo.toml:**
```toml
[workspace.dependencies]
xxhash-rust = { version = "0.8", features = ["xxh64"] }
zstd = "0.13"
lz4_flex = "0.11"
bitflags = "2.4"
memmap2 = "0.9"
```

**vibe-assets Cargo.toml:**
```toml
[dependencies]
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
