
# Vibe Engine – Asset Pack & Cooking Specification (v1)

> Historical design. Status and filenames below refer to the original proposal. See [current project and pack formats](README.md#earlier-designs) before using it.

## Purpose

This document defines the **v1 asset packaging system** for the Vibe Engine.
It specifies how source assets are transformed, cooked, packaged, indexed,
and loaded at runtime.

The goals are:
- Fast startup and streaming
- Deterministic builds
- Platform-specific optimization
- Minimal runtime I/O overhead
- Clear separation of authoring vs runtime data

---

## High-Level Pipeline

```
Content/ (source assets)
   ↓
Import Pipeline (Editor-time)
   ↓
.vibe/Cache/ (canonical intermediate assets)
   ↓
Cook Pipeline (Build-time)
   ↓
.vibe/Cooked/<platform>/
   ├── assets.pack
   └── assets.index
```

---

## Key Concepts

### Source Assets
Raw, editable assets under `Content/`:
- Textures: png, tga, exr
- Meshes: gltf, glb
- Audio: wav, ogg
- Scenes/materials: .vscene, .vmat (text formats)

### Import Cache
Editor-generated intermediate representations:
- Canonical texture formats (e.g., KTX2)
- Mesh caches (optimized topology)
- Thumbnails
- Shader intermediates

Stored under:
```
.vibe/Cache/
```

### Cooked Assets
Platform-optimized runtime assets:
- GPU-ready formats
- Compressed & aligned
- No editor-only data

Stored under:
```
.vibe/Cooked/<platform>/
```

---

## Asset Identity

Each asset is identified by a **stable GUID**.

- GUID is stored in a `.vmeta` sidecar file
- References always use GUIDs, not paths
- Paths are human-friendly but non-authoritative

Example:
```
Content/Textures/wood.png
Content/Textures/wood.png.vmeta
```

---

## Pack Files

### assets.pack

A binary container holding all cooked asset data for a platform.

#### Characteristics
- Large sequential binary file
- Append-only during generation
- Chunk-based layout
- Alignment-friendly

#### Logical Layout

```
[PackHeader]
[ChunkData...]
```

#### PackHeader (v1)
| Field | Description |
|-----|-------------|
| magic | b"VPCK" |
| version | u32 |
| endian | u8 |
| flags | u32 |
| reserved | padding |

#### Chunk Layout

Each chunk represents one cooked asset variant.

```
[ChunkHeader][Payload]
```

##### ChunkHeader
| Field | Description |
|------|-------------|
| asset_guid | u128 |
| asset_type | u16 |
| codec | u8 |
| flags | u8 |
| compressed_size | u32 |
| uncompressed_size | u32 |
| alignment | u16 |
| reserved | padding |

Payload is optionally compressed.

---

## Index File

### assets.index

A compact binary lookup table mapping asset GUIDs to pack locations.

#### Loaded entirely at startup.

#### Index Entry
| Field | Description |
|------|-------------|
| asset_guid | u128 |
| asset_type | u16 |
| pack_offset | u64 |
| compressed_size | u32 |
| uncompressed_size | u32 |
| codec | u8 |
| flags | u8 |

#### Runtime Use
- Build in-memory hashmap: GUID → IndexEntry
- Pack file handle remains open

---

## Codecs

Supported in v1:
- None (raw)
- LZ4
- Zstd

Codec is specified per chunk.

---

## Packer Tool

### Responsibilities
1. Enumerate cook roots (default scene, always-include assets)
2. Resolve dependencies transitively
3. Select correct platform variants
4. Serialize chunks into assets.pack
5. Emit assets.index

### Determinism Rules
- Stable sort by GUID before packing
- Stable compression settings
- Identical input → identical output

---

## Runtime Loading Model

### Startup
1. Load `assets.index` into memory
2. Open `assets.pack`
3. Initialize asset registry

### Asset Load
1. Request asset by GUID
2. Lookup index entry
3. Read byte range from pack
4. Decompress if needed
5. Upload/instantiate resource

### Streaming
- Chunk-level granularity
- Optional future support for sub-chunks (mips, LODs)

---

## Platform Notes

### Desktop
- File I/O or memory-mapped packs
- GPU uploads via staging buffers

### Web
- Single pack fetch preferred
- HTTP range requests if available
- Avoid many small files

---

## Development vs Shipping

| Mode | Assets |
|----|-------|
| Editor | Loose cache files |
| Dev Build | Optional loose cooked |
| Shipping | Packed assets only |

---

## Versioning

- Pack format versioned via header
- Index version must match pack version
- Forward-compatible via feature flags

---

## Non-Goals (v1)

- Hot-reloading packs at runtime
- Patch/DLC support
- Encrypted packs
- Asset-level delta updates

---

## Future Extensions

- Multiple pack files
- Streaming zones / chunks
- Asset labels & priorities
- Encrypted / signed packs
- Virtualized texture support

---

## Summary

The `.pack` + `.index` system provides:
- Fast, scalable asset loading
- Clean separation of editor/runtime concerns
- Deterministic, CI-friendly builds
- A solid foundation for future AAA features

This specification defines **v1** and is expected to evolve.
