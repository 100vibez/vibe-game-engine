# Rendering Engine - Current State

**Last Updated:** January 4, 2026

## Status Summary

The Vibe rendering engine has a **production-ready AAA foundation** with modern PBR rendering, IBL, shadows, post-processing, TAA, SSR, Fog, Contact Shadows, and now **GPU-Driven Rendering Infrastructure** (Phase 1 Foundation complete).

---

## Feature Status

### Core Rendering ✅ Complete

| Feature | Status | Quality |
|---------|--------|---------|
| Forward PBR | ✅ Complete | Production |
| Cook-Torrance BRDF | ✅ Complete | Production |
| HDR Pipeline | ✅ Complete | Production |
| Multi-light Support | ✅ Complete | Up to 100 lights |

### Lighting ✅ Complete

| Feature | Status | Notes |
|---------|--------|-------|
| Directional Lights | ✅ Complete | 4 max, with shadows |
| Point Lights | ✅ Complete | 64 max |
| Spot Lights | ✅ Complete | 32 max |
| Ambient Light | ✅ Complete | Global fill |
| IBL (GPU) | ✅ Complete | Split-sum, <1s startup |

### Shadows ✅ Complete

| Feature | Status | Notes |
|---------|--------|-------|
| Shadow Mapping | ✅ Complete | 2048×2048 default |
| PCF Filtering | ✅ Complete | 4 quality levels |
| Shadow Bias | ✅ Complete | Configurable |
| **Contact Shadows** | ✅ Complete | Screen-space ray marching |

### Post-Processing ✅ Complete

| Feature | Status | Notes |
|---------|--------|-------|
| **TAA** | ✅ Complete | Halton jitter, history, neighborhood clamp |
| **SSR** | ✅ Complete | View-space ray marching, binary search refinement |
| SSAO | ✅ Complete | 16-64 samples |
| Bloom | ✅ Complete | 5 mip levels |
| Tone Mapping | ✅ Complete | 5 operators |
| FXAA | ✅ Complete | 3 quality levels |
| Gamma Correction | ✅ Complete | Configurable |

### Atmospheric Effects ✅ Complete

| Feature | Status | Notes |
|---------|--------|-------|
| **Fog** | ✅ Complete | Linear/Exp/Exp² + height fog |
| Skybox | ✅ Complete | Procedural + cube map |

### Materials ✅ Complete

| Feature | Status | Notes |
|---------|--------|-------|
| Metallic-Roughness | ✅ Complete | glTF 2.0 |
| Base Color Texture | ✅ Complete | With modulation |
| Normal Maps | ✅ Complete | Tangent-space |
| Metallic-Roughness Texture | ✅ Complete | Combined |
| Emissive | ✅ Complete | HDR support |
| Ambient Occlusion | ✅ Complete | Texture-based |
| Alpha Cutoff | ✅ Complete | Mask mode |

### GPU-Driven Architecture ✅ Phase 1 Complete

| Feature | Status | Notes |
|---------|--------|-------|
| **Render Graph** | ✅ Complete | Automatic barriers, resource aliasing, pass scheduling |
| **GPU Scene Buffers** | ✅ Complete | 100K+ objects, O(changes) updates |
| **GPU Frustum Culling** | ✅ Complete | Compute shader, bounding sphere tests |
| **Indirect Drawing** | ✅ Complete | PbrIndirectPipeline, single draw call |
| **MergedMeshBuffer** | ✅ Complete | Concatenated vertices/indices |

---

## Recently Completed (January 2026)

### TAA (Temporal Anti-Aliasing) ✅ AAA Complete

**Status:** Full AAA-grade compute shader implementation complete (January 2026).

**Implementation:**
- **Compute shader** (8x8 workgroups) for better parallelism
- Halton(2,3) jitter sequence (8 samples)
- Ping-pong history buffers for all temporal data
- Closest-depth velocity selection (2x2) for edge stability
- Depth + normal disocclusion detection
- YCoCg variance clipping with temporal moments
- Adaptive per-pixel feedback based on confidence
- Reactive mask support for particles/transparents

**AAA-Style Parameters:**
```rust
TaaSettings {
    // Adaptive feedback
    feedback_min: 0.05,       // Low confidence → more current
    feedback_max: 0.95,       // High confidence → more history
    motion_sensitivity: 0.10, // Velocity rejection
    reactive_scale: 1.0,      // Particles/transparents

    // Disocclusion detection
    depth_reject_rel: 0.01,   // Relative depth threshold
    depth_reject_abs: 0.001,  // Absolute depth threshold
    normal_dot_min: 0.80,     // Normal similarity

    // Variance clipping
    clip_k: 1.25,             // Neighborhood variance
    clip_k_hist: 1.75,        // History moments
    luma_diff_scale: 2.0,     // Brightness sensitivity

    // HDR
    exposure_ratio: 1.0,      // History exposure compensation
}
```

**Quality Presets:**
- `TaaSettings::default()` - Balanced quality/performance
- `TaaSettings::quality()` - Maximum stability
- `TaaSettings::performance()` - Fast convergence
- `TaaSettings::anti_ghosting()` - Aggressive rejection

**GPU Compatibility (Key Architectural Decision):**

WebGPU storage texture support varies by GPU. We use guaranteed formats:

| Texture | Format | Storage? | Rationale |
|---------|--------|----------|-----------|
| Color HDR | `Rgba16Float` | ✅ Yes | Standard HDR, guaranteed storage |
| Moments | `Rgba16Float` | ✅ Yes | Guaranteed; stores E[Y], E[Y²] in .xy |
| Motion | `Rg16Float` | ❌ No | Written by GBuffer (render attachment) |
| Depth | `R32Float` | ❌ No | Written by GBuffer (render attachment) |
| Normals | `Rgba16Float` | ❌ No | Written by GBuffer (render attachment) |
| Reactive | `R8Unorm` | ❌ No | Written by render pass |

**Key Insight:** Motion vectors, depth, and normals are written by the GBuffer render pass, not compute. Only TAA outputs (color, moments) need storage binding.

**Runtime Format Detection:**
```rust
texture_formats::supports_storage_write(&device, format) -> bool
```

**Bind Group Structure (Compute):**
```
Group 0 (Input):  11 bindings - textures + samplers
Group 1 (Output): 2 bindings  - storage textures (color, moments)
Group 2 (Params): 1 binding   - uniform buffer
```

**Bugs Fixed (January 2026):**
1. Motion vectors texture now properly initialized to zero (added COPY_DST usage)
2. Jitter now applied to correct projection matrix column (`cols[2]` not `cols[3]`)
3. Moments format changed from `Rg16Float` to `Rgba16Float` for GPU compatibility

**Files:**
- `crates/vibe-renderer/src/taa.rs` (~2100 lines, full AAA implementation)
- `crates/vibe-renderer/src/shaders/taa.wgsl` (~380 lines, compute shader)

**Pipeline Integration:**
```
HDR Scene → TAA Resolve (compute) → Bloom → Tonemapping → FXAA → Output
```

**Documentation:**
- [TAA Implementation](../archive/taa.md) - Full architectural decisions
- [Post-Processing Docs](../../docs/rendering/post-processing.md) - User-facing TAA guide

### SSR (Screen-Space Reflections) ✅ Complete

**Status:** Full implementation complete (January 2026). Debugged and refined for artifact-free rendering.

**Implementation:**
- **View-space ray marching** with proper depth reconstruction at each step
- **Binary search refinement** (8 steps) for precise hit location
- **Direct view-space Z comparison** (`-p.z` vs `-scene_pos.z`) for accurate depth testing
- **Self-intersection bias** (`ray_bias` parameter) with grazing angle scaling
- **Multiple artifact rejection checks:**
  - **Grazing origin angle** (ndotv < 0.4) - reject unstable reflections at surface edges
  - **Grazing hit angle** (hit_ndotr < 0.45) - reject hits on curved surface silhouettes
  - **Depth edge detection** - reject hits at depth discontinuities (object edges)
  - **Backface rejection** - reject hits where surface faces away from ray
- **Conservative confidence** calculation with multiple fades:
  - Edge fade (screen border)
  - Distance fade (far rays)
  - Reflection direction fade (horizontal rays less reliable)
  - Hit angle fade (grazing hits less reliable)
  - Depth edge fade (silhouette hits less reliable)
- **Separate composite pass** - runs after SSR compute, before TAA
- **Reflection mask** in forward pass alpha channel for roughness-based blending

**Architecture:**
```
Forward Pass → HDR + Depth + Reflection Mask (alpha)
      ↓
SSR Compute (view-space ray marching, half-res)
      ↓
SSR Composite (fullscreen blend pass)
      ↓
TAA → Bloom → Tonemap → FXAA
```

**Quality Settings:**
```rust
SsrSettings {
    max_steps: 512,          // Ray march iterations (fine stepping)
    max_distance: 100.0,     // World units
    stride: 0.1,             // Initial step size (fine for accuracy)
    stride_multiplier: 1.02, // Gradual adaptive stepping
    thickness: 0.5,          // Depth intersection tolerance
    ray_bias: 0.02,          // Self-intersection avoidance
    binary_search_steps: 8,  // Hit refinement iterations
    edge_fade_start: 0.8,    // Screen edge fadeout
    intensity: 1.0,          // Global multiplier
}
```

**Key Fixes (January 2026):**
1. Switched from screen-space DDA to view-space ray marching with position reconstruction
2. Added grazing angle rejection at origin (ndotv < 0.4) to eliminate spiky artifacts on curved surfaces
3. Added grazing hit angle rejection (hit_ndotr < 0.45) to fix floor reflections of spheres
4. Added depth edge detection to reject hits at object silhouettes
5. Used `textureLoad` for depth sampling (nearest neighbor) instead of bilinear filtering

**Quality Presets:**
- `SsrSettings::default()` - Balanced quality/performance
- `SsrSettings::quality()` - Higher step count, finer detail
- `SsrSettings::performance()` - Fewer steps, larger stride

**Files:**
- `crates/vibe-renderer/src/ssr.rs` (~1300 lines)
- `crates/vibe-renderer/src/shaders/ssr.wgsl` (~430 lines, compute shader)
- `crates/vibe-renderer/src/shaders/ssr_composite.wgsl` (~120 lines, fullscreen blend)

**Memory Budget (1080p, half-res):**
| Resource | Size |
|----------|------|
| SSR Output (960×540, Rgba16Float) | ~4 MB |
| SSR Composite Output (1920×1080, Rgba16Float) | ~16 MB |
| **Total** | ~20 MB |

**Usage:**
```rust
let camera_uniform = SsrCameraUniform::new(view, proj, position, near, far);
post_process.apply_with_ssr(
    &device, &queue, &mut encoder, &output_view,
    &depth_view, &normal_view, &camera_uniform,
    motion_vectors.as_ref()
);
```

### Fog System ✅

**Implementation:**
- Three modes: Linear, Exponential, ExponentialSquared
- Height-based fog with configurable base height and falloff
- HDR-compatible (applied before tonemapping)
- Scene resource integration

**Files:**
- `crates/vibe-renderer/src/fog.rs`
- `examples/fog-demo/` - demonstration scene

**Usage:**
```rust
let fog = FogSettings {
    enabled: true,
    mode: FogMode::ExponentialSquared,
    color: [0.6, 0.65, 0.75],
    density: 0.015,
    height_falloff: 0.05,
    ..Default::default()
};
```

### Contact Shadows ✅

**Implementation:**
- Screen-space ray marching toward light
- Configurable steps (4-16), max distance (0.3-1.0m)
- Quality presets: Low, Medium, High, Ultra
- Combined with traditional shadow maps

**Files:**
- `crates/vibe-renderer/src/contact_shadows.rs`
- Updated `pbr_forward.wgsl` with ray march functions

**Quality Settings:**
| Preset | Steps | Max Distance |
|--------|-------|--------------|
| Low | 4 | 0.3m |
| Medium | 8 | 0.5m |
| High | 12 | 0.7m |
| Ultra | 16 | 1.0m |

### FXAA (Fast Approximate Anti-Aliasing) ✅

**Implementation:**
- Production-grade FXAA 3.x algorithm based on Timothy Lottes' NVIDIA implementation
- Diagonal neighbor sampling (NW, NE, SW, SE) for edge detection
- Classic edge direction computation from luma gradients
- Two-pass sampling along edge direction (inner 1/3, 2/3 + outer 0, 1)
- Luma containment check to prevent over-blurring
- Quality presets with configurable span_max (6-12)

**Bug Fixed (January 2026):**
- Complete shader rewrite with production-grade algorithm (previous implementation had incorrect edge blending)

**Files:**
- `crates/vibe-renderer/src/fxaa.rs`
- `crates/vibe-renderer/src/shaders/fxaa.wgsl` (rewritten)

**Algorithm:**
```wgsl
// Edge direction from diagonal luma gradients
dir = vec2(
    -((l_nw + l_ne) - (l_sw + l_se)),
     ((l_nw + l_sw) - (l_ne + l_se))
);
// Normalize and clamp span, then sample along edge
```

### GPU-Driven Architecture ✅ Phase 1 Foundation Complete

**Status:** Full Phase 1 implementation complete (January 2026). Infrastructure for AAA-scale rendering.

**Modules Implemented:**

| Module | Files | Tests | Purpose |
|--------|-------|-------|---------|
| `graph/` | 8 files | 95 | Render graph with dependency resolution, aliasing |
| `scene/` | 5 files | 30 | GPU-resident scene data, incremental updates |
| `culling/` | 3 files | 20 | GPU frustum culling compute shader |

**Render Graph** (`vibe_renderer::graph`):
- `RenderGraph` - Builder for frame rendering
- `RenderPassBuilder` / `ComputePassBuilder` - Fluent API for pass declaration
- `ResourceHandle` - Type-safe handles with generation counters
- `CompiledGraph` - Optimized execution order with automatic barriers
- `ResourcePool` - Texture/buffer reuse across frames
- `AliasingOptimizer` - Memory savings via resource aliasing

**GPU Scene** (`vibe_renderer::scene`):
- `GpuScene` - Central scene manager with dirty tracking
- `ObjectData` (128 bytes) - Per-object transform data
- `ObjectMetadata` (48 bytes) - Bounding sphere, mesh/material IDs
- `MaterialData` (64 bytes) - GPU-compatible PBR materials
- `MergedMeshBuffer` - All geometry in single vertex/index buffer

**GPU Culling** (`vibe_renderer::culling`):
- `GpuCullingPipeline` - Compute shader pipeline wrapper
- `Frustum` - Plane extraction from view-projection matrix
- `gpu_cull.wgsl` - Compute shader for bounding sphere tests
- Outputs `DrawIndexedIndirect` commands for visible objects

**Indirect Rendering** (`vibe_renderer::PbrIndirectPipeline`):
- `pbr_indirect.wgsl` - Shader reading from storage buffers
- Uses `@builtin(instance_index)` for object lookup
- Bind group 7 for scene storage buffers
- Single indirect draw call for entire scene

**Integration** (`vibe_engine::AutoRenderState`):
- `enable_gpu_rendering()` - Opt-in activation
- `disable_gpu_rendering()` - Fallback to per-object path
- `entity_to_object` mapping for ECS sync

**Memory Budget (100K objects at 1080p):**
| Buffer | Size |
|--------|------|
| Object transforms | 12.8 MB |
| Object metadata | 4.8 MB |
| Materials | 64 KB |
| Merged vertices (10M) | 120 MB |
| Merged indices (30M) | 120 MB |
| **Total** | ~258 MB |

---

## Demo Examples

| Demo | Features Tested | Command |
|------|-----------------|---------|
| `taa-demo` | TAA anti-aliasing on thin geometry, high-contrast edges | `cargo run -p taa-demo` |
| `fog-demo` | Height/distance fog, atmospheric effects | `cargo run -p fog-demo` |
| `contact-shadows-demo` | Fine shadow detail, object contact shadows | `cargo run -p contact-shadows-demo` |
| `post-processing-demo` | HDR, Bloom, SSAO, FXAA, Tonemapping | `cargo run -p post-processing-demo` |
| `ibl-demo` | IBL reflections, metallic materials | `cargo run -p ibl-demo` |
| `shadow-demo` | Shadow mapping, PCF filtering | `cargo run -p shadow-demo` |

---

## Not Yet Implemented

### High Priority (Next Phase)

| Feature | Impact | Effort | Dependencies |
|---------|--------|--------|--------------|
| Volumetric Lighting | High | Medium | ✅ TAA ready |
| Clustered Lighting | High | High | None |

### Medium Priority

| Feature | Impact | Effort | Dependencies |
|---------|--------|--------|--------------|
| CSM (Cascaded Shadows) | Medium | Medium | None |
| PCSS | Medium | Medium | None |

### Lower Priority

| Feature | Impact | Effort | Dependencies |
|---------|--------|--------|--------------|
| Clearcoat Material | Low | Low | None |
| Anisotropic | Low | Medium | None |
| SSS | Medium | High | Deferred/MRT |

**Note:** GPU-Driven Rendering infrastructure is now complete (Phase 1). See "GPU-Driven Architecture" section above.

---

## Implementation Queue

### ✅ Batch 1 Complete (No Dependencies)
1. ~~TAA~~ ✅ - Foundational for all temporal effects
2. ~~Fog~~ ✅ - Quick atmospheric enhancement
3. ~~Contact Shadows~~ ✅ - Quick visual depth improvement

### ✅ Batch 2 Complete (TAA Available)
4. ~~SSR~~ ✅ - Dynamic reflections with TAA temporal stability

### Batch 3 (Ready - TAA/SSR Available)
5. **Volumetric Lighting** - Needs TAA for temporal reprojection (READY)

### Batch 4 (Architecture)
6. **Clustered Lighting** - Major change, enables 1000+ lights
7. **CSM** - Better outdoor shadows

---

## Performance Benchmarks

### Current Performance (RTX 3060, 1080p)

| Scene | Draw Calls | Frame Time | FPS |
|-------|------------|------------|-----|
| Simple (10 objects) | 15 | 2ms | 500+ |
| Medium (100 objects) | 150 | 8ms | 120+ |
| Complex (500 objects) | 700 | 16ms | 60 |

### TAA Performance Impact

| Configuration | Frame Time Impact |
|---------------|-------------------|
| TAA Disabled | Baseline |
| TAA Performance | +0.3ms |
| TAA Default | +0.5ms |
| TAA Quality | +0.8ms |

### Memory Usage

| Resource | Size | Notes |
|----------|------|-------|
| IBL Textures | ~2 MB | |
| Shadow Map | 16 MB | |
| HDR Buffer (1080p) | 16 MB | |
| SSR Output (half-res) | ~4 MB | 960×540 Rgba16Float |
| SSR Composite | ~16 MB | 1920×1080 Rgba16Float |
| TAA History (2x Rgba16Float) | 32 MB | |
| TAA Depth (2x R32Float) | 16 MB | |
| TAA Normals (2x Rgba16Float) | 32 MB | |
| TAA Moments (2x Rgba16Float) | 32 MB | Uses .xy only; Rgba16F for GPU compat |
| TAA Motion (Rg16Float) | 8 MB | |
| TAA Reactive (R8Unorm) | 2 MB | |
| Post-process | ~8 MB | |
| **Total (TAA + SSR)** | **~142 MB** | At 1080p |

---

## Known Issues

### Rendering

1. **Shadow acne** on some geometry with default bias
   - Workaround: Adjust bias per-scene

2. **IBL seams** visible on some cube map edges
   - Low priority, barely visible in practice

3. **TAA ghosting** on fast-moving objects
   - Mitigated by velocity rejection

### Performance

1. ~~**No instancing**~~ - ✅ RESOLVED: GPU-driven indirect rendering now available
   - Use `enable_gpu_rendering()` for single-draw-call rendering

2. **Light loop in shader** - All lights processed for all pixels
   - Planned: Clustered lighting (Phase 3)

---

## Architecture Notes

### Bind Group Organization

| Group | Content | Frequency |
|-------|---------|-----------|
| 0 | Camera | Per-frame |
| 1 | Lighting | Per-frame |
| 2 | Model/Material | Per-object |
| 3 | Shadow + Contact Shadow | Per-frame |
| 4 | Material Textures | Per-material |
| 5 | IBL | Per-scene |
| 6 | Fog | Per-frame |

### Post-Processing Pipeline

```
HDR Scene → SSR Compute → SSR Composite → TAA Resolve → Bloom → Tonemapping → FXAA → Output
```

### Shader Count

| Type | Count | Total Lines |
|------|-------|-------------|
| Vertex | 7 | ~280 |
| Fragment | 11 | ~2620 |
| Compute | 4 | ~830 |

---

## Next Steps

**Phase 2 SSR Complete!** Next priorities:

1. **Migrate existing passes to Render Graph** - Apply new infrastructure
2. **Implement CSM (Cascaded Shadow Maps)** - Better outdoor shadows
3. **Implement Volumetric Lighting** - TAA ready, atmospheric effects
4. **Implement Clustered Lighting** - Phase 3, 10,000+ lights

See [Rendering Roadmap](../roadmap/rendering.md) for full plan.

---

## Related Documents

- [Rendering Foundation (Completed)](../archive/rendering-foundation.md)
- [IBL GPU Migration (Completed)](../archive/ibl-gpu-migration.md)
- [Rendering Roadmap](../roadmap/rendering.md)
- [Post-Processing Integration (Completed)](../archive/post-processing.md)

---

## Research Sources

### TAA
- [Temporal Antialiasing Starter Pack - Alex Tardif](https://alextardif.com/TAA.html)
- [Intel TAA Implementation](https://github.com/GameTechDev/TAA)
- [Temporal Anti Aliasing Step by Step](https://ziyadbarakat.wordpress.com/2020/07/28/temporal-anti-aliasing-step-by-step/)

### SSR
- [Screen Space Reflection - ZZNEWCLEAR13](https://zznewclear13.github.io/posts/screen-space-reflection-en/)
- [High Performance SSR Algorithm](https://maorachow.github.io/3d/graphics/2024/09/11/a-high-performance-screen-space-reflection-algorithm.html)
- [AMD FidelityFX SSSR](https://gpuopen.com/fidelityfx-sssr/)

### Volumetric Lighting
- [Frostbite Volumetric Rendering](https://www.slideshare.net/DICEStudio/physically-based-and-unified-volumetric-rendering-in-frostbite)
- [GPU Gems 3 - Volumetric Light Scattering](https://developer.nvidia.com/gpugems/gpugems3/part-ii-light-and-shadows/chapter-13-volumetric-light-scattering-post-process)

### Clustered Lighting
- [WebGPU Clustered Shading - toji](https://github.com/toji/webgpu-clustered-shading)
- [WebGPU Forward+ Renderer](https://github.com/brycej217/WebGPU-Forward-Plus-and-Clustered-Deferred-Renderer)
- [WebGPU Clustered Rendering - Charles Wang](https://charleszw.com/projects/webgpu-clustered)

---

*Status: Active Development*
*Review: Weekly*
