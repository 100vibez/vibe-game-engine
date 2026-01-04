# Rendering Engine - Current State

**Last Updated:** January 4, 2026

## Status Summary

The Vibe rendering engine has a **production-ready AAA foundation** with modern PBR rendering, IBL, shadows, post-processing, and now **TAA, Fog, and Contact Shadows**.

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
- [TAA Implementation Plan](../../docs/TAA_IMPLEMENTATION_PLAN.md) - Full architectural decisions
- [Post-Processing Docs](../../docs/rendering/post-processing.md) - User-facing TAA guide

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
| SSR | High | Medium | ✅ TAA ready |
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
| GPU-Driven Rendering | High | Very High | Clustered Lighting |

---

## Implementation Queue

### ✅ Batch 1 Complete (No Dependencies)
1. ~~TAA~~ ✅ - Foundational for all temporal effects
2. ~~Fog~~ ✅ - Quick atmospheric enhancement
3. ~~Contact Shadows~~ ✅ - Quick visual depth improvement

### Batch 2 (Ready - TAA Available)
4. **SSR** - Needs TAA for temporal filtering (READY)
5. **Volumetric Lighting** - Needs TAA for temporal reprojection (READY)

### Batch 3 (Architecture)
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
| TAA History (2x Rgba16Float) | 32 MB | |
| TAA Depth (2x R32Float) | 16 MB | |
| TAA Normals (2x Rgba16Float) | 32 MB | |
| TAA Moments (2x Rgba16Float) | 32 MB | Uses .xy only; Rgba16F for GPU compat |
| TAA Motion (Rg16Float) | 8 MB | |
| TAA Reactive (R8Unorm) | 2 MB | |
| Post-process | ~8 MB | |
| **Total TAA** | **~122 MB** | At 1080p |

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

1. **No instancing** - Duplicate objects cause extra draw calls
   - Planned: Instance rendering

2. **Light loop in shader** - All lights processed for all pixels
   - Planned: Clustered lighting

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
HDR Scene → TAA Resolve → Bloom → Tonemapping → FXAA → Output
```

### Shader Count

| Type | Count | Total Lines |
|------|-------|-------------|
| Vertex | 6 | ~250 |
| Fragment | 10 | ~2500 |
| Compute | 3 | ~400 |

---

## Next Steps

1. **Implement SSR** - High visual impact, TAA ready
2. **Implement Volumetric Lighting** - Dramatic visuals, TAA ready
3. **Plan Clustered Lighting** - Scalability for 1000+ lights

See [Rendering Roadmap](../roadmap/rendering.md) for full plan.

---

## Related Documents

- [Rendering Foundation (Completed)](../completed/rendering-foundation.md)
- [IBL GPU Migration (Completed)](../completed/ibl-gpu-migration.md)
- [Rendering Roadmap](../roadmap/rendering.md)
- [Post-Processing Integration (Completed)](../completed/post-processing-integration.md)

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
