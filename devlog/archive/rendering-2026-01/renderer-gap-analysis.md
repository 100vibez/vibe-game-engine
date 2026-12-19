# Vibe Renderer vs 2026 AAA Baseline - Gap Analysis

> **Historical record.** This comparison assessed the January 2026 renderer.
> See the [feature matrix](../../../docs/rendering/feature-matrix.md) and [current test results](../../status/rendering.md). [January 2026 collection](README.md)

**Created:** January 2026
**Purpose:** Compare current Vibe renderer capabilities against state-of-the-art AAA standards

---

## Executive Summary

Vibe Renderer is a **modern, well-structured forward rendering engine** with excellent PBR and post-processing support. It achieves professional-quality output through complete IBL, AAA-style TAA, and HDR pipeline.

**Strengths:**
- Complete physically-based rendering (Cook-Torrance BRDF)
- Full split-sum IBL (irradiance, prefilter, BRDF LUT)
- AAA-grade TAA with disocclusion, reactive masks, variance clamping
- HDR pipeline with proper tone mapping
- Clean, modular architecture on WebGPU

**Critical Gaps for AAA:**
- No render graph (manual command buffer encoding)
- No GPU-driven rendering (culling, indirect draws)
- No cascaded shadow mapping (CSM)
- No screen-space reflections (SSR)
- No volumetric lighting

**Verdict:** Production-ready for **mid-scale games**. Needs significant infrastructure work for **open-world AAA** titles.

---

## 1. Modern Rendering Architecture

### 2026 AAA Baseline Requirements

| Feature | Required | Vibe Status | Gap |
|---------|----------|-------------|-----|
| **Render Graph / Frame Graph** | Yes | ❌ Not implemented | **Critical** |
| Transient resource aliasing | Yes | ❌ Not implemented | High |
| Automatic barrier generation | Yes | ❌ Manual | High |
| Async compute scheduling | Yes | ❌ Single queue | Medium |
| **GPU-driven rendering** | Yes | ❌ Not implemented | **Critical** |
| Indirect draws (DrawIndirect) | Yes | ❌ Not implemented | **Critical** |
| GPU frustum culling | Yes | ❌ CPU only | High |
| GPU occlusion culling (HZB) | Yes | ❌ Not implemented | High |
| GPU LOD selection | Yes | ❌ Not implemented | Medium |
| Instance compaction | Yes | ❌ Not implemented | Medium |
| **Bindless / Descriptor indexing** | Where supported | ❌ Not implemented | Medium |
| Large texture/material sets | Bindless preferred | ❌ Fixed bind groups | Medium |
| **PSO / Pipeline caching** | Yes | ⚠️ Partial | Low |
| Shader permutation management | Yes | ❌ Not implemented | Medium |

### What Vibe Has

```
Current Architecture:
├── Forward Rendering (PbrPipeline)
├── Manual command buffer encoding
├── Fixed bind group layout (Groups 0-8)
├── Single command queue
├── Per-frame resource creation
└── No render graph abstraction
```

### Gap Analysis

**Render Graph: Critical Gap**

Without a render graph, Vibe cannot:
- Automatically optimize pass ordering
- Alias transient resources (memory savings)
- Generate barriers automatically
- Enable easy pass composition/reordering
- Support async compute scheduling

**GPU-Driven Rendering: Critical Gap**

Without GPU-driven rendering, Vibe:
- Issues one draw call per object (CPU bottleneck)
- Cannot handle very dense geometry
- Frustum culling is CPU-bound
- No hierarchical culling possible

### Recommendation

| Priority | Action | Effort | Impact |
|----------|--------|--------|--------|
| 1 | Implement basic render graph | High | Enables async compute, barrier opt |
| 2 | Add GPU frustum culling | Medium | 10-100x draw call reduction |
| 3 | Implement DrawIndirect | Medium | Enables GPU-driven draws |
| 4 | Add instance batching | Medium | Reduces draw call overhead |

---

## 2. Geometry & World Scalability

### 2026 AAA Baseline Requirements

| Feature | Required | Vibe Status | Gap |
|---------|----------|-------------|-----|
| **Virtualized geometry ** | Tier A | ❌ Not implemented | Future |
| Meshlet/cluster-based rendering | Tier A | ❌ Not implemented | Future |
| Hierarchical GPU culling | Tier A | ❌ Not implemented | High |
| Streaming geometry | Tier B | ❌ Not implemented | Medium |
| **Texture streaming** | Yes | ❌ Not implemented | Medium |
| Feedback-based streaming | Where available | ❌ Not implemented | Low |
| **World partition / cell streaming** | Large worlds | ❌ Not implemented | Medium |
| Background asset uploads | Yes | ❌ Not implemented | Medium |

### What Vibe Has

```
Current Geometry Handling:
├── Static mesh data (Vertex/Index buffers)
├── No LOD system
├── No instancing infrastructure
├── No streaming (all assets loaded upfront)
└── No world partitioning
```

### Gap Analysis

**Virtualized Geometry: Future Feature**

Virtualized geometry is a major architectural undertaking. However, Vibe could benefit from:
- Basic LOD system (discrete levels)
- Mesh instancing for repeated objects
- Streaming for large worlds

**Texture Streaming: Medium Priority**

Without texture streaming:
- All textures must fit in VRAM
- Long initial load times
- No mipmap feedback optimization

### Recommendation

| Priority | Action | Effort | Impact |
|----------|--------|--------|--------|
| 1 | Add discrete LOD system | Medium | Enables large scenes |
| 2 | Implement mesh instancing | Medium | 10-100x for repeated objects |
| 3 | Add basic texture streaming | High | Enables open worlds |
| 4 | World partitioning (cell system) | High | Enables open worlds |

---

## 3. Lighting & Shadows

### 2026 AAA Baseline Requirements

| Feature | Required | Vibe Status | Gap |
|---------|----------|-------------|-----|
| **Hybrid GI (dynamic GI)** | Tier A | ❌ Not implemented | Future |
| Software ray tracing fallback | Tier B | ❌ Not implemented | High |
| Light probes / baked GI | Tier C | ⚠️ IBL only | Medium |
| **Virtual Shadow Maps** | Tier A | ❌ Not implemented | High |
| **Cascaded Shadow Maps (CSM)** | Yes | ❌ Not implemented | **High** |
| Shadow atlas management | Yes | ❌ Per-light maps | Medium |
| Ray-traced shadows | Tier A | ❌ Not available (WebGPU) | N/A |
| **Tiered reflections** | Yes | ⚠️ IBL only | **High** |
| SSR (Screen-Space Reflections) | Yes | ❌ Not implemented | **High** |
| Planar reflections | Optional | ❌ Not implemented | Low |
| RT reflections | Tier A | ❌ Not available (WebGPU) | N/A |
| **Clustered/Tiled lighting** | Many lights | ❌ Not implemented | **High** |
| 1000+ dynamic lights | Tier A | ❌ Max 100 | High |

### What Vibe Has

```
Current Lighting:
├── Directional Lights (4 max, with shadows)
├── Point Lights (64 max, no shadows)
├── Spot Lights (32 max, no shadows)
├── Ambient Light (global)
├── IBL (complete split-sum)
│   ├── Irradiance Map (diffuse)
│   ├── Prefilter Map (specular, 5 mips)
│   └── BRDF LUT
└── Forward light loop (all lights per pixel)

Current Shadows:
├── Single shadow map per directional light
├── PCF filtering (4 quality levels)
├── Contact shadows (screen-space ray march)
└── Configurable bias
```

### Gap Analysis

**Cascaded Shadow Maps: High Priority**

Without CSM:
- Shadow quality degrades rapidly with distance
- Cannot cover large outdoor scenes
- Single shadow map = trade-off between coverage and quality

**Screen-Space Reflections: High Priority**

Without SSR:
- Reflections limited to environment (IBL)
- No dynamic object reflections
- No local reflection detail

**Clustered Lighting: High Priority**

Without clustered lighting:
- All lights evaluated for all pixels (O(n) per pixel)
- 100+ lights = significant performance hit
- Cannot scale to AAA light counts

### Recommendation

| Priority | Action | Effort | Impact |
|----------|--------|--------|--------|
| 1 | **Implement CSM** | Medium | Enables large outdoor scenes |
| 2 | **Implement SSR** | Medium | Dynamic reflections |
| 3 | **Implement clustered lighting** | High | 1000+ lights possible |
| 4 | Add point light shadows (cubemap) | Medium | Complete shadow coverage |
| 5 | Add SSGI (screen-space GI) | High | Cheap dynamic GI |

---

## 4. Temporal Rendering

### 2026 AAA Baseline Requirements

| Feature | Required | Vibe Status | Gap |
|---------|----------|-------------|-----|
| **Robust motion vectors** | Yes | ✅ Implemented | None |
| Per-object motion | Yes | ⚠️ Static only | Medium |
| Skinned mesh motion | Yes | ❌ Not implemented | Medium |
| Camera-relative rendering | Optional | ❌ Not implemented | Low |
| **Disocclusion handling** | Yes | ✅ Depth + normal | None |
| **Reactive masks** | Yes | ✅ Implemented | None |
| **TAA (production quality)** | Yes | ✅ AAA-grade | None |
| YCoCg variance clipping | Yes | ✅ Implemented | None |
| Temporal moments | Yes | ✅ Implemented | None |
| Adaptive feedback | Yes | ✅ Implemented | None |
| **Temporal upscaling ** | Yes | ❌ Not implemented | Medium |
| **DLSS / FSR integration** | Plugin | ❌ Not implemented | Medium |
| Frame generation | Optional | ❌ Not implemented | Low |

### What Vibe Has

```
Current TAA (AAA-Grade):
├── Compute shader implementation (8x8 workgroups)
├── Halton(2,3) jitter sequence (8 samples)
├── Motion vector reprojection
├── Depth + normal disocclusion detection
├── YCoCg color space clipping
├── Temporal moments (E[Y], E[Y²])
├── Adaptive per-pixel feedback (0.05-0.95)
├── Reactive mask support
└── Exposure compensation for HDR
```

### Gap Analysis

**TAA: Excellent - No Gap**

Vibe's TAA implementation matches AAA standards with:
- Proper disocclusion detection
- Variance-guided clamping
- Adaptive confidence-based blending
- Reactive mask for particles/transparents

**Temporal Upscaling: Medium Priority**

No native upscaling means:
- No super-resolution capability
- Cannot render at lower resolution for performance
- Missing vendor integrations (DLSS, FSR)

### Recommendation

| Priority | Action | Effort | Impact |
|----------|--------|--------|--------|
| 1 | Add per-object motion vectors | Medium | Better TAA on moving objects |
| 2 | Implement temporal upscaling | High | Performance scaling |
| 3 | FSR 2.0 integration | Medium | AMD upscaling |
| 4 | DLSS integration (if native) | Medium | NVIDIA upscaling |

---

## 5. Post-Processing & Cinematics

### 2026 AAA Baseline Requirements

| Feature | Required | Vibe Status | Gap |
|---------|----------|-------------|-----|
| **HDR-first pipeline** | Yes | ✅ Implemented | None |
| Linear-light rendering | Yes | ✅ Implemented | None |
| HDR output support | Yes | ⚠️ SDR only | Low |
| Gamut mapping | Yes | ❌ Not implemented | Low |
| **Tone mapping** | Yes | ✅ 5 operators | None |
| Exposure control | Yes | ✅ Implemented | None |
| Auto-exposure | Yes | ❌ Not implemented | Medium |
| **Bloom** | Yes | ✅ Multi-mip HDR | None |
| **Motion blur** | Yes | ❌ Not implemented | Medium |
| Camera motion blur | Yes | ❌ Not implemented | Medium |
| Per-object motion blur | Yes | ❌ Not implemented | Medium |
| **Depth of field** | Yes | ❌ Not implemented | Medium |
| Bokeh DOF | Optional | ❌ Not implemented | Low |
| **Lens effects** | Yes | ⚠️ Partial | Low |
| Chromatic aberration | Optional | ❌ Not implemented | Low |
| Vignette | Optional | ❌ Not implemented | Low |
| Lens distortion | Optional | ❌ Not implemented | Low |
| **Volumetric fog** | Yes | ⚠️ Screen-space only | **High** |
| Volumetric lighting | Yes | ❌ Not implemented | **High** |
| God rays / light shafts | Yes | ❌ Not implemented | Medium |
| **Clouds** | Tier A | ❌ Not implemented | Low |

### What Vibe Has

```
Current Post-Processing:
├── TAA (compute, AAA-grade)
├── SSAO (16-64 samples, bilateral blur)
├── Bloom (5 mip levels, Karis average)
├── Tone mapping (5 operators)
├── FXAA (4 quality levels)
├── Fog (linear/exp/exp², height-based)
└── Gamma correction

Missing:
├── Motion blur
├── Depth of field
├── Volumetric lighting
├── Light shafts
├── Auto-exposure
└── Lens effects (CA, vignette, distortion)
```

### Gap Analysis

**Volumetric Lighting: High Priority**

Without volumetric lighting:
- No god rays through windows/trees
- Fog doesn't interact with lights properly
- Missing atmospheric depth cues

**Motion Blur: Medium Priority**

Without motion blur:
- Fast motion looks choppy at 30-60 FPS
- Less cinematic feel
- Missing AAA standard feature

**Depth of Field: Medium Priority**

Without DOF:
- No focus/defocus effects
- Less cinematic compositions
- Missing AAA standard feature

### Recommendation

| Priority | Action | Effort | Impact |
|----------|--------|--------|--------|
| 1 | **Volumetric lighting** | High | Dramatic visuals, TAA ready |
| 2 | Motion blur (camera + per-object) | Medium | Cinematic motion |
| 3 | Depth of field | Medium | Cinematic focus |
| 4 | Auto-exposure (histogram) | Medium | Dynamic lighting adapt |
| 5 | Lens effects pack | Low | Polish |

---

## 6. Materials

### 2026 AAA Baseline Requirements

| Feature | Required | Vibe Status | Gap |
|---------|----------|-------------|-----|
| **Metallic-Roughness PBR** | Yes | ✅ Implemented | None |
| Base color + texture | Yes | ✅ Implemented | None |
| Normal mapping | Yes | ✅ Implemented | None |
| Metallic-Roughness texture | Yes | ✅ Implemented | None |
| Emissive (HDR) | Yes | ✅ Implemented | None |
| Ambient occlusion | Yes | ✅ Implemented | None |
| Alpha cutoff | Yes | ✅ Implemented | None |
| **Clearcoat** | Yes | ❌ Not implemented | Medium |
| **Anisotropy** | Yes | ❌ Not implemented | Medium |
| **Subsurface scattering** | Yes | ❌ Not implemented | High |
| Transmission (glass) | Yes | ❌ Not implemented | Medium |
| **Hair shading** | Specialized | ❌ Not implemented | High |
| **Cloth shading** | Specialized | ❌ Not implemented | Medium |
| Layered materials | Optional | ❌ Not implemented | Low |
| Parallax occlusion mapping | Optional | ❌ Not implemented | Low |
| Detail textures | Optional | ❌ Not implemented | Low |

### What Vibe Has

```
Current Material System:
├── Metallic-Roughness workflow (glTF 2.0)
├── 5 texture types per material
│   ├── Base Color (RGBA, sRGB)
│   ├── Metallic-Roughness (RG)
│   ├── Normal (tangent-space)
│   ├── Emissive (RGB, HDR)
│   └── Ambient Occlusion (R)
├── Alpha cutoff for transparency
├── Normal scale control
├── AO strength control
└── Emissive intensity multiplier
```

### Gap Analysis

**Subsurface Scattering: High Priority**

Without SSS:
- Skin looks plasticky
- No translucency for leaves, wax, etc.
- Missing key material type for characters

**Hair/Cloth: Medium Priority**

Without specialized shaders:
- Hair looks like solid geometry
- Cloth lacks proper anisotropic response
- Limited character rendering quality

### Recommendation

| Priority | Action | Effort | Impact |
|----------|--------|--------|--------|
| 1 | Add clearcoat layer | Low | Car paint, wet surfaces |
| 2 | Add anisotropy | Medium | Brushed metal, hair base |
| 3 | Add transmission | Medium | Glass, thin materials |
| 4 | Add SSS (screen-space) | High | Skin, translucent materials |
| 5 | Hair shading model | High | Character quality |

---

## 7. Performance Features

### 2026 AAA Baseline Requirements

| Feature | Required | Vibe Status | Gap |
|---------|----------|-------------|-----|
| **Variable Rate Shading (VRS)** | Where available | ❌ Not in WebGPU | N/A |
| **Sampler feedback** | Where available | ❌ Not in WebGPU | N/A |
| **Mesh shaders** | Where available | ❌ Not in WGSL | N/A |
| **Deep profiling** | Yes | ⚠️ Basic | Medium |
| GPU timing queries | Yes | ⚠️ Limited | Medium |
| Pass visualization | Yes | ❌ Not implemented | Low |
| Resource tracking | Yes | ❌ Not implemented | Low |
| **Async compute** | Yes | ❌ Single queue | Medium |
| **Instance rendering** | Yes | ❌ Not implemented | **High** |
| **Frustum culling (GPU)** | Yes | ❌ Not implemented | **High** |
| **Occlusion culling** | Yes | ❌ Not implemented | High |

### What Vibe Has

```
Current Performance Features:
├── Quality presets (Low/Medium/High/Ultra)
├── Per-effect quality settings
├── Configurable shadow resolution
├── TAA feedback adaptation
└── Basic wgpu profiling markers

Missing:
├── Instance rendering
├── GPU culling
├── Async compute
├── Draw call batching
└── Detailed GPU profiling
```

### Gap Analysis

**Instance Rendering: High Priority**

Without instancing:
- 1000 trees = 1000 draw calls
- CPU becomes bottleneck before GPU
- Cannot handle dense vegetation/particles

**GPU Culling: High Priority**

Without GPU culling:
- All objects submitted regardless of visibility
- CPU frustum culling doesn't scale
- No hierarchical culling possible

### Recommendation

| Priority | Action | Effort | Impact |
|----------|--------|--------|--------|
| 1 | **Add instance rendering** | Medium | 10-100x for vegetation |
| 2 | **GPU frustum culling** | Medium | Scales to millions |
| 3 | Add async compute | Medium | TAA parallel with depth |
| 4 | Implement HZB occlusion | High | Reduces overdraw |
| 5 | Add GPU profiler integration | Low | Debug performance |

---

## 8. Cross-Platform & API Coverage

### 2026 AAA Baseline Requirements

| Feature | Required | Vibe Status | Gap |
|---------|----------|-------------|-----|
| **DirectX 12** | Windows/Console | Via wgpu | Indirect |
| **Vulkan** | Windows/Linux/Android | Via wgpu | Indirect |
| **Metal** | Apple | Via wgpu | Indirect |
| **WebGPU** | Browser | ✅ Native target | None |
| **Feature tiers** | Yes | ⚠️ Quality presets only | Medium |
| Graceful fallbacks | Yes | ⚠️ Limited | Medium |
| RT path (where available) | Tier A | ❌ Not in WebGPU | N/A |

### What Vibe Has

```
Current Platform Support:
├── WebGPU (native via wgpu)
│   ├── DirectX 12 backend
│   ├── Vulkan backend
│   ├── Metal backend
│   └── WebGPU browser backend
├── Quality presets (Low/Medium/High/Ultra)
└── Basic feature detection (storage format support)
```

### Gap Analysis

**Feature Tiers: Medium Priority**

Current presets only adjust quality parameters. True feature tiers would:
- Disable expensive features on low-end hardware
- Enable advanced features on high-end
- Adapt to available GPU features

### Recommendation

| Priority | Action | Effort | Impact |
|----------|--------|--------|--------|
| 1 | Define explicit feature tiers | Low | Clearer compatibility |
| 2 | Add feature capability detection | Medium | Runtime adaptation |
| 3 | Implement fallback paths | Medium | Wider compatibility |

---

## Summary: Priority Roadmap

### Phase 1: Foundation (High Impact, Medium Effort)

| Feature | Effort | Impact | Dependencies |
|---------|--------|--------|--------------|
| **Cascaded Shadow Maps** | Medium | High | None |
| **Screen-Space Reflections** | Medium | High | TAA (ready) |
| **Instance Rendering** | Medium | High | None |
| **GPU Frustum Culling** | Medium | High | Compute shaders (ready) |

### Phase 2: Scalability (High Impact, High Effort)

| Feature | Effort | Impact | Dependencies |
|---------|--------|--------|--------------|
| **Clustered Lighting** | High | High | None |
| **Render Graph** | High | High | Architecture change |
| **Volumetric Lighting** | High | High | TAA (ready) |
| **DrawIndirect Support** | Medium | High | GPU culling |

### Phase 3: Cinematics (Medium Impact, Medium Effort)

| Feature | Effort | Impact | Dependencies |
|---------|--------|--------|--------------|
| Motion Blur | Medium | Medium | Motion vectors (ready) |
| Depth of Field | Medium | Medium | None |
| Auto-Exposure | Medium | Medium | HDR (ready) |
| Temporal Upscaling | High | Medium | TAA (ready) |

### Phase 4: Materials (Medium Impact, Variable Effort)

| Feature | Effort | Impact | Dependencies |
|---------|--------|--------|--------------|
| Clearcoat | Low | Low | None |
| Anisotropy | Medium | Medium | None |
| Transmission | Medium | Medium | None |
| SSS | High | High | May need MRT |

### Phase 5: Future (High Effort, Platform Dependent)

| Feature | Effort | Impact | Dependencies |
|---------|--------|--------|--------------|
| Virtualized Geometry | Very High | Very High | GPU-driven |
| Hybrid GI | Very High | Very High | RT or software fallback |
| DLSS/FSR Integration | Medium | High | Vendor SDKs |

---

## Current vs Target Comparison

```
                    Current Vibe          2026 AAA Baseline
                    ─────────────         ─────────────────
Architecture        Forward + Post        Render Graph + GPU-Driven
Lighting            100 lights max        1000+ (clustered)
Shadows             Single map/light      CSM + VSM + RT
Reflections         IBL only              SSR + Probes + RT
GI                  IBL ambient           hybrid dynamic GI
TAA                 ✅ AAA-grade          ✅ With upscaling
Post-FX             Basic set             Full cinematic
Materials           Standard PBR          Extended (SSS, hair, etc.)
Culling             CPU                   GPU (HZB, meshlets)
Draw Calls          Per-object            GPU-driven indirect
```

---

## Conclusion

**Vibe Renderer is ~60% of the way to a 2026 AAA baseline.**

The core rendering quality (PBR, IBL, TAA) is excellent. The gaps are primarily in:

1. **Scalability** - GPU-driven rendering, culling, instancing
2. **Shadows** - CSM for large worlds
3. **Reflections** - SSR for dynamic objects
4. **Volumetrics** - Light shafts, volumetric fog
5. **Architecture** - Render graph for optimization

**Recommended Focus Order:**
1. CSM + SSR (immediate visual impact)
2. Instancing + GPU Culling (performance scaling)
3. Clustered Lighting + Volumetrics (AAA completeness)
4. Render Graph (enables future optimizations)

---

*Document Version: 1.0*
*Analysis Date: January 2026*
