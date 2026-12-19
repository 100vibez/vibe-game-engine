# Pass Implementation Plan

> **Historical record.** This pass layout and division of work date from January 2026.
> See the [current renderer design](../../../docs/rendering/design.md) and [roadmap](../../roadmap/render-engine.md). [January 2026 collection](README.md)

> Status: superseded for active renderer overhaul tasks. Use
> `devlog/roadmap/render-engine.md` as the single source of truth.

## Overview

This document outlines the parallel implementation strategy for completing the render graph pass architecture and replacing `auto_render`.

## Work Streams (Parallel)

### Stream A: Core Geometry Passes
**Files:** `pass/opaque_pass.rs`, `pass/transparent_pass.rs`, `pass/depth_prepass.rs`

1. **DepthPrepass** - Early-Z culling + HiZ generation
   - Integrate existing `depth_prepass/hiz.rs`
   - Output: depth buffer, HiZ pyramid

2. **OpaquePass** - PBR forward rendering
   - Integrate existing `pbr/forward.rs`
   - Input: shadow atlas, depth, scene geometry
   - Output: HDR color

3. **TransparentPass** - Sorted transparent geometry
   - Back-to-front sorting
   - Input: HDR color (blend), depth (read-only)
   - Output: HDR color

### Stream B: Post-Process Passes
**Files:** `pass/bloom_pass.rs`, `pass/tonemap_pass.rs`, `pass/aa_pass.rs`

1. **BloomPass** - HDR bloom extraction
   - Integrate existing `bloom.rs`
   - Input: HDR color
   - Output: bloom texture

2. **TonemapPass** - HDR to SDR
   - Integrate existing `tonemapping.rs`
   - Input: HDR color, bloom texture
   - Output: LDR surface

3. **AAPass** - Anti-aliasing (TAA/FXAA)
   - Integrate existing `taa/` and `fxaa.rs`
   - Input: LDR color, motion vectors
   - Output: final surface

### Stream C: Effect Passes
**Files:** `pass/ssao_pass.rs`, `pass/ssr_pass.rs`

1. **SSAOPass** - Screen-space ambient occlusion
   - Integrate existing `ssao.rs`
   - Input: depth, normals
   - Output: AO texture

2. **SSRPass** - Screen-space reflections
   - Integrate existing `ssr/`
   - Input: HDR color, depth, HiZ
   - Output: SSR texture

### Stream D: Integration
**Files:** `vibe-engine/src/render/` (new), modifications to `game.rs`

1. **RenderWorld extraction** - Extract data from ECS to render world
2. **Scene binding** - Connect passes to scene geometry
3. **Game loop integration** - Replace auto_render calls
4. **Remove auto_render** - Delete old system

## Dependencies

```
DepthPrepass ──┬──> OpaquePass ──┬──> TransparentPass ──> BloomPass ──> TonemapPass ──> AAPass
               │                 │
               └──> SSAOPass     └──> SSRPass
               │
ShadowPass ────┘
SkyboxPass ────────> OpaquePass
```

## Implementation Order

### Phase 1 (Parallel - Streams A, B, C)
- All pass implementations can proceed in parallel
- Each pass is self-contained in its own file
- Tests for each pass

### Phase 2 (Sequential - Stream D)
- Requires Phase 1 passes to be complete
- Integration and auto_render replacement

## Quality Gates (per CONTRIBUTING.md)

Each pass must have:
- [ ] `cargo fmt` clean
- [ ] `cargo clippy` clean (pedantic)
- [ ] Unit tests for non-GPU logic
- [ ] Doc comments on public API
- [ ] < 500 lines per file
- [ ] No bare `.unwrap()` in library code

## File Structure After Completion

```
crates/vibe-renderer/src/pass/
├── mod.rs              # Node trait exports and pass re-exports
├── node.rs             # Node trait, PassResources
├── shadow_pass.rs      # ✅ Done
├── skybox_pass.rs      # ✅ Done
├── depth_prepass.rs    # Stream A
├── opaque_pass.rs      # Stream A
├── transparent_pass.rs # Stream A
├── ssao_pass.rs        # Stream C
├── ssr_pass.rs         # Stream C
├── bloom_pass.rs       # Stream B
├── tonemap_pass.rs     # Stream B
└── aa_pass.rs          # Stream B (TAA + FXAA)

crates/vibe-engine/src/
├── render/             # New - Stream D
│   ├── mod.rs
│   ├── extraction.rs   # ECS -> RenderWorld
│   └── pipeline.rs     # Default pipeline setup
└── auto_render/        # To be removed after integration
```
