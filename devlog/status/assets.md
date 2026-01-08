# Asset System - Current Status

Binary asset packaging and management system for Vibe Game Engine.

**Status:** Complete (v1)
**Tests:** 291 passing
**Completed:** January 2026

---

## Feature Status

### Asset Pack System v1 - Complete

| Feature | Status | Notes |
|---------|--------|-------|
| Binary pack format (.vpack) | Complete | Chunk-based with alignment |
| Index format (.vidx) | Complete | GUID-sorted entries |
| Zstd compression | Complete | High compression ratio |
| LZ4 compression | Complete | Fast decompression |
| Deterministic builds | Complete | Same input = same output |
| GUID-based identity | Complete | UUID v4 asset identifiers |
| Asset URI scheme | Complete | `asset://guid/...` and `asset://path/...` |
| Project descriptor | Complete | `vibe.project.toml` parsing |
| VMeta sidecar files | Complete | Per-asset metadata |
| Asset registry | Complete | Directory scanning, binary save/load |
| Asset store | Complete | Runtime pack reading |
| Packer tool | Complete | Builds packs from registry |

---

## Module Structure

```
crates/vibe-assets/src/
 pack/           # Binary pack format
    mod.rs       # Module exports
    header.rs    # PackHeader (64 bytes), ChunkHeader (32 bytes)
    codec.rs     # Zstd/LZ4 compression
    writer.rs    # Pack file writing
    reader.rs    # Pack file reading
    error.rs     # PackError enum
 index/          # Pack index format
    mod.rs       # Module exports
    header.rs    # IndexHeader (64 bytes), IndexEntry (56 bytes)
    writer.rs    # Index file writing
    reader.rs    # Index file reading
 project/        # Project infrastructure
    mod.rs       # Module exports
    descriptor.rs# vibe.project.toml parsing
    paths.rs     # Project path resolution
 guid.rs         # AssetGuid (UUID v4)
 vmeta.rs        # VMeta sidecar files
 uri.rs          # Asset URI parsing
 registry.rs     # Asset registry
 store.rs        # AssetStore for runtime loading
 packer.rs       # Pack building tool
```

---

## Key Types

### AssetGuid

128-bit UUID for stable asset identity across sessions and machines.

```rust
let guid = AssetGuid::new();           // Generate new
let guid = AssetGuid::from_bytes(b);   // From bytes
let guid = AssetGuid::parse_str("..."); // From string
```

### Asset URI

Reference assets by GUID or path.

```rust
// By GUID
"asset://550e8400-e29b-41d4-a716-446655440000/texture.png"

// By path (resolved via project)
"asset://textures/grass.png"
```

### VMeta

Sidecar files storing per-asset metadata.

```toml
# grass.png.vmeta
schema_version = 1

[guid]
value = "550e8400-e29b-41d4-a716-446655440000"

[import_settings]
format = "BC7"
generate_mipmaps = true
```

### Pack/Index Format

| File | Magic | Purpose |
|------|-------|---------|
| `.vpack` | `VPACK001` | Asset data chunks |
| `.vidx` | `VIDX0001` | GUID-to-offset index |

---

## Test Coverage

| Module | Tests | Coverage |
|--------|-------|----------|
| guid | 12 | Comprehensive |
| pack/header | 18 | All struct sizes |
| pack/codec | 24 | Roundtrip, edge cases |
| pack/writer | 16 | Write operations |
| pack/reader | 18 | Read + validation |
| index/header | 12 | All struct sizes |
| index/writer | 14 | Write operations |
| index/reader | 16 | Read + validation |
| vmeta | 22 | TOML roundtrip |
| uri | 18 | Parse + validation |
| project | 28 | Descriptor + paths |
| registry | 35 | Scan + closure |
| store | 24 | Load + errors |
| packer | 34 | Determinism + full builds |
| **Total** | **291** | |

---

## Dependencies Added

```toml
# Workspace dependencies
xxhash-rust = { version = "0.8", features = ["xxh64"] }
zstd = "0.13"
lz4_flex = "0.11"
bitflags = "2.4"
memmap2 = "0.9"
```

---

## Related Documents

- [Asset Pack Architecture](../research/asset-pack-architecture-v1.md) - Design document
- [Asset Pack Implementation Roadmap](../research/asset-pack-implementation-roadmap.md) - Implementation plan (complete)
- [Vibe Project Spec](../research/vibe-project-spec.md) - Project file format
- [Pack Index Spec](../research/vibe-pack-index-spec-v1.md) - Binary format spec
- [Asset Pack Spec](../research/vibe_asset_pack_spec_v1.md) - Pack format spec

---

*Last Updated: January 2026*
