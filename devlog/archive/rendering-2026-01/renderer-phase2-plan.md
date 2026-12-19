# Vibe Renderer Phase 2+ Comprehensive Plan

> **Historical record.** The targets, estimates and file paths belong to the January 2026 plan.
> Follow the [current rendering roadmap](../../roadmap/render-engine.md). [January 2026 collection](README.md)

**Version:** 1.0
**Created:** January 2026
**Branch:** `feature/renderer-phase2`
**Target:** Feature-complete AAA renderer (WebGPU-first)

---

> Status: superseded for active work. The single task list is now maintained in
> `devlog/roadmap/render-engine.md`. This document is retained for
> historical reference only.

## Executive Summary

This document synthesizes research from:
- `render-capability-spec.md` - Tiered web-first architecture
- `renderer-gap-analysis.md` - Gap analysis vs 2026 AAA baseline
- `antialiasing.md` & `taa-research.md` - Temporal rendering (✅ implemented)
- SIGGRAPH 2025 Advances in Real-Time Rendering course

### Current State (Phase 1 Complete ✅)

| Feature | Status |
|---------|--------|
| Render Graph | ✅ 95 tests |
| GPU Frustum Culling | ✅ Compute shader |
| Indirect Drawing | ✅ PbrIndirectPipeline |
| Persistent Scene Buffers | ✅ 100K+ objects |
| TAA (AAA-grade) | ✅ Full implementation |
| PBR + IBL | ✅ Cook-Torrance, split-sum |
| Post-processing | ✅ SSAO, Bloom, FXAA, Fog |

### Gap to AAA Baseline: ~40% remaining

**Critical Gaps:**
1. Shadows: CSM, Shadow Atlas, Point Light Shadows
2. Reflections: SSR with HiZ
3. Lighting: Clustered/Tiled (1000+ lights)
4. Volumetrics: Volumetric lighting/fog
5. Occlusion: HiZ pyramid culling
6. Cinematics: DOF, Motion Blur, Auto-exposure

---

## Architecture Principles (from render-capability-spec.md)

### Tiered Approach

| Tier | Target | Features |
|------|--------|----------|
| **Tier 0** | WebGPU (all platforms) | Bindful "bindless-like", GPU-driven, software feedback |
| **Tier 1** | Native Enhanced | Subgroup ops, larger arrays, async compute |
| **Tier 2** | Native Ultra | Mesh shaders (optional accelerator) |

### Bind Group Model (3 groups)

| Group | Content | Frequency |
|-------|---------|-----------|
| **BG0** | Frame/Scene uniforms, lights, samplers | Per-frame |
| **BG1** | Texture heaps (2D arrays per class) | Slow-changing |
| **BG2** | Tables (materials, instances, draws) | Per-pass |

### Key Invariants
- Every feature has a Tier 0 path
- No system assumes true bindless
- Mesh shaders are optional accelerators only
- Web correctness is baseline correctness

---

## Phase 2: Shadows & Reflections (4-6 weeks)

### 2.1 Cascaded Shadow Maps (CSM)

**Priority:** Critical
**Effort:** 2-3 weeks
**Dependencies:** Render graph (✅)

#### Technical Specification

```
Cascade Configuration (4 cascades):
├── Cascade 0: 0-10m   (2048×2048, highest detail)
├── Cascade 1: 10-30m  (2048×2048)
├── Cascade 2: 30-100m (2048×2048)
└── Cascade 3: 100-500m (2048×2048)

Shadow Atlas: 8192×8192 Depth32Float (64 MB)
Split Scheme: Practical (λ=0.5 blend log/linear)
Filtering: PCF with cascade blending
```

#### Implementation

```rust
pub struct CascadedShadowMap {
    atlas: wgpu::Texture,           // 8K×8K
    cascades: [ShadowCascade; 4],
    split_distances: [f32; 5],
    view_proj_matrices: [Mat4; 4],
}

pub struct ShadowCascade {
    viewport: Rect,                 // Position in atlas
    view_proj: Mat4,
    near: f32,
    far: f32,
}
```

#### Shader (shadow_csm.wgsl)

```wgsl
fn sample_shadow_csm(world_pos: vec3<f32>, view_depth: f32) -> f32 {
    // Select cascade based on view depth
    var cascade_idx = select_cascade(view_depth);

    // Blend zone for smooth transitions
    let blend = cascade_blend_factor(view_depth, cascade_idx);

    // Sample current and next cascade
    let shadow0 = sample_cascade(world_pos, cascade_idx);
    let shadow1 = sample_cascade(world_pos, cascade_idx + 1u);

    return mix(shadow0, shadow1, blend);
}
```

#### Files to Create
- `crates/vibe-renderer/src/shadow/csm.rs`
- `crates/vibe-renderer/src/shadow/cascade.rs`
- `crates/vibe-renderer/src/shaders/shadow_csm.wgsl`
- `crates/vibe-renderer/src/shaders/shadow_csm_render.wgsl`

#### Success Criteria
- [ ] 4 cascades rendering with stable edges
- [ ] Smooth cascade transitions (blend zones)
- [ ] <2ms shadow pass for complex scenes
- [ ] No shimmer on camera movement

---

### 2.2 Depth Prepass + HiZ Pyramid

**Priority:** Critical (enables SSR & occlusion culling)
**Effort:** 1 week
**Dependencies:** None

#### Technical Specification

```
Depth Prepass: Full resolution Depth32Float
HiZ Pyramid: Mip chain (11 levels for 2K)
Format: R32Float (min depth per 2x2)
Usage: SSR ray marching, occlusion culling
```

#### Implementation

```rust
pub struct HiZPyramid {
    texture: wgpu::Texture,     // Full mip chain
    mip_views: Vec<wgpu::TextureView>,
    pipeline: wgpu::ComputePipeline,
}

impl HiZPyramid {
    pub fn build(&self, encoder: &mut CommandEncoder, depth: &wgpu::TextureView) {
        // Mip 0: Copy from depth
        // Mip N: Min of 2x2 from Mip N-1
    }
}
```

#### Files to Create
- `crates/vibe-renderer/src/hiz/mod.rs`
- `crates/vibe-renderer/src/hiz/pyramid.rs`
- `crates/vibe-renderer/src/shaders/hiz_reduce.wgsl`

---

### 2.3 Screen-Space Reflections (SSR)

**Priority:** High
**Effort:** 2-3 weeks
**Dependencies:** HiZ Pyramid, TAA (✅)

#### Technical Specification

```
Algorithm: Hierarchical Ray Marching (HiZ)
Resolution: Half-res (upscale after)
Max Steps: 64 (configurable)
Max Distance: 100 units
Thickness: 0.1-0.5 (configurable)
Temporal: TAA integration for stability
Fallback: IBL for ray misses
```

#### Implementation

```wgsl
// ssr.wgsl - Hierarchical ray marching
fn trace_ray_hiz(origin: vec3<f32>, dir: vec3<f32>) -> SSRHit {
    var t = 0.0;
    var level = 0u;  // Start at finest mip

    for (var i = 0u; i < max_steps; i++) {
        let pos = origin + dir * t;
        let screen = project_to_screen(pos);

        if (!in_bounds(screen)) { break; }

        // Sample HiZ at current level
        let scene_z = sample_hiz(screen, level);
        let ray_z = pos.z;

        // Hit test
        if (ray_z > scene_z && ray_z < scene_z + thickness) {
            // Refine at level 0
            if (level == 0u) {
                return SSRHit { hit: true, uv: screen, ... };
            }
            level = level - 1u;  // Descend hierarchy
        } else {
            // March forward
            t += step_size * f32(1u << level);
            if (ray_z < scene_z) { level = min(level + 1u, max_level); }
        }
    }
    return SSRHit { hit: false };
}
```

#### Hybrid Reflection Blending

```wgsl
fn get_reflection(
    ssr: vec4<f32>,      // SSR result (a = confidence)
    ibl: vec3<f32>,      // Environment fallback
    roughness: f32,
    fresnel: f32
) -> vec3<f32> {
    // SSR fades with roughness (use IBL for rough surfaces)
    let ssr_weight = ssr.a * (1.0 - roughness * roughness);

    // Screen-edge fade
    let edge_fade = screen_edge_fade(ssr.uv);

    return mix(ibl, ssr.rgb, ssr_weight * edge_fade);
}
```

#### Files to Create
- `crates/vibe-renderer/src/ssr/mod.rs`
- `crates/vibe-renderer/src/ssr/trace.rs`
- `crates/vibe-renderer/src/ssr/resolve.rs`
- `crates/vibe-renderer/src/shaders/ssr_trace.wgsl`
- `crates/vibe-renderer/src/shaders/ssr_resolve.wgsl`

#### Success Criteria
- [ ] Reflections on flat/curved surfaces
- [ ] Roughness-based blur integration
- [ ] Temporal stability via TAA
- [ ] Graceful IBL fallback
- [ ] <2ms at 1080p half-res

---

### 2.4 Shadow Atlas Management

**Priority:** Medium
**Effort:** 1-2 weeks
**Dependencies:** CSM

#### Technical Specification

```
Atlas Size: 8192×8192 Depth32Float
Allocation: Shelf/guillotine packing
Max Lights: 64 shadow-casting
Per-Light Resolution: 256-2048 (distance-based)
Eviction: LRU when atlas full
```

#### Files to Create
- `crates/vibe-renderer/src/shadow/atlas.rs`
- `crates/vibe-renderer/src/shadow/allocator.rs`

---

### 2.5 Point/Spot Light Shadows

**Priority:** Medium
**Effort:** 1-2 weeks
**Dependencies:** Shadow Atlas

#### Technical Specification

```
Point Lights: Dual-paraboloid or cubemap atlas slots
Spot Lights: Single frustum, perspective projection
Filtering: PCF or PCSS (soft shadows)
```

---

### Phase 2 Milestones

| Week | Deliverable | Validation |
|------|-------------|------------|
| 1 | Depth prepass + HiZ | Pyramid visualized |
| 2 | CSM core | 4 cascades rendering |
| 3 | CSM polish | Smooth transitions |
| 4 | SSR ray marching | Basic reflections |
| 5 | SSR + TAA | Temporal stability |
| 6 | Shadow atlas | Multi-light shadows |

---

## Phase 3: Scalable Lighting (4-6 weeks)

### 3.1 HiZ Occlusion Culling

**Priority:** High
**Effort:** 1-2 weeks
**Dependencies:** HiZ Pyramid (Phase 2)

#### Technical Specification

```
Algorithm: GPU compute, test bounding boxes against HiZ
Integration: Extends existing GPU culling pipeline
Reduction: 50-80% overdraw reduction (typical scenes)
```

#### Implementation

```wgsl
// Extend gpu_cull.wgsl
fn is_occluded(bounds: BoundingBox, hiz: texture_2d<f32>) -> bool {
    // Project AABB to screen
    let screen_aabb = project_aabb(bounds);

    // Select HiZ mip based on AABB size
    let mip = select_hiz_mip(screen_aabb);

    // Sample HiZ (max depth in region)
    let hiz_depth = sample_hiz_max(screen_aabb, mip);

    // Object's closest depth
    let obj_near = bounds_near_depth(bounds);

    return obj_near > hiz_depth;  // Behind occluders
}
```

---

### 3.2 Clustered/Tiled Shading

**Priority:** Critical
**Effort:** 3-4 weeks
**Dependencies:** Render graph (✅)

#### Technical Specification

```
Cluster Grid: 16×9×24 (screen tiles × depth slices)
Tile Size: 64×64 pixels
Depth Slices: 24 (logarithmic distribution)
Max Lights Per Cluster: 256
Target: 1,000+ lights at 60 FPS
```

#### Alternative: Stochastic Tile-Based (SIGGRAPH 2025)

Based on HypeHype's "Stochastic Tile-Based Lighting":
- Two-stage resampling (big-tile → small-tile)
- Stratified reservoir sampling
- Scales from mobile to high-end PC

```wgsl
// stochastic_lighting.wgsl
fn select_lights_stochastic(tile: vec2<u32>, seed: u32) -> array<u32, 8> {
    // Big tile: coarse light selection
    let candidates = big_tile_lights[tile / 4u];

    // Reservoir sampling for importance
    var reservoir = Reservoir();
    for (var i = 0u; i < candidates.count; i++) {
        let light = lights[candidates.indices[i]];
        let weight = light_importance(light, tile_center);
        reservoir.update(light, weight, seed + i);
    }

    return reservoir.selected;
}
```

#### Files to Create
- `crates/vibe-renderer/src/lighting/clustered.rs`
- `crates/vibe-renderer/src/lighting/cluster_builder.rs`
- `crates/vibe-renderer/src/shaders/cluster_build.wgsl`
- `crates/vibe-renderer/src/shaders/cluster_cull.wgsl`

#### Success Criteria
- [ ] 1,000 lights at 60 FPS
- [ ] 10,000 lights at 30 FPS
- [ ] No visible cluster boundaries
- [ ] Debug visualization mode

---

### 3.3 Light Culling Optimizations

**Priority:** Medium
**Effort:** 1 week
**Dependencies:** Clustered shading

- Cone culling for spotlights
- Sphere-frustum intersection optimization
- Early-out for empty clusters

---

### Phase 3 Milestones

| Week | Deliverable | Validation |
|------|-------------|------------|
| 1-2 | HiZ occlusion culling | Overdraw reduced |
| 2-3 | Cluster data structures | Unit tests |
| 3-4 | Light assignment compute | Debug viz |
| 4-5 | Clustered PBR integration | 1K lights |
| 5-6 | Optimization | 10K lights |

---

## Phase 4: Volumetrics & Atmosphere (4-6 weeks)

### 4.1 Volumetric Lighting

**Priority:** High
**Effort:** 3-4 weeks
**Dependencies:** CSM, Clustered lighting

#### Technical Specification

```
Algorithm: Froxel-based ray marching with temporal reprojection
Resolution: 160×90×64 (half-res 3D volume at 1080p)
Samples: 64 per ray
Temporal: 16-frame history
Scattering: Henyey-Greenstein phase function
Memory: ~20 MB at 1080p
```

#### Implementation

```wgsl
// volumetric_inject.wgsl
@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let voxel = gid;
    let world_pos = froxel_to_world(voxel);

    // Sample fog density
    let density = sample_fog_density(world_pos);
    if (density < 0.001) { return; }

    // Accumulate in-scattered light
    var in_scatter = vec3<f32>(0.0);

    // Directional lights (with CSM shadows)
    for (var i = 0u; i < dir_light_count; i++) {
        let shadow = sample_shadow_csm(world_pos);
        let phase = henyey_greenstein(view_dir, light_dir, g);
        in_scatter += light_color * shadow * phase * density;
    }

    // Clustered point/spot lights
    let cluster = get_cluster(voxel);
    for (var j = 0u; j < cluster.light_count; j++) {
        // Sample light with shadow
        in_scatter += evaluate_local_light(cluster.lights[j], world_pos);
    }

    textureStore(froxel_volume, voxel, vec4(in_scatter, density));
}
```

#### Files to Create
- `crates/vibe-renderer/src/volumetric/mod.rs`
- `crates/vibe-renderer/src/volumetric/froxels.rs`
- `crates/vibe-renderer/src/volumetric/raymarch.rs`
- `crates/vibe-renderer/src/shaders/volumetric_inject.wgsl`
- `crates/vibe-renderer/src/shaders/volumetric_raymarch.wgsl`
- `crates/vibe-renderer/src/shaders/volumetric_temporal.wgsl`

#### Success Criteria
- [ ] God rays through windows
- [ ] Light shafts in fog
- [ ] Temporal stability (no flicker)
- [ ] <3ms at 1080p

---

### 4.2 Atmospheric Scattering

**Priority:** Medium
**Effort:** 2 weeks
**Dependencies:** Volumetric infrastructure

- Rayleigh scattering (blue sky)
- Mie scattering (sun halo)
- Aerial perspective (distance haze)

---

### Phase 4 Milestones

| Week | Deliverable | Validation |
|------|-------------|------------|
| 1-2 | Froxel grid + injection | Debug viz |
| 2-3 | Ray marching | Basic god rays |
| 3-4 | Temporal reprojection | Stable |
| 4-5 | Atmospheric scattering | Sky color |
| 5-6 | Polish | <3ms |

---

## Phase 5: Cinematics (4-6 weeks)

### 5.1 Depth of Field

**Priority:** Medium
**Effort:** 2 weeks

#### Technical Specification

```
Algorithm: Gather-based circular bokeh
Quality Tiers: 16/32/64 samples
Features: Near/far blur, bokeh shape, CoC
```

### 5.2 Motion Blur

**Priority:** Medium
**Effort:** 2 weeks
**Dependencies:** Per-object motion vectors

#### Technical Specification

```
Algorithm: Tile-based velocity (McGuire)
Features: Camera + per-object blur
Tile Size: 20×20 pixels
Max Blur: 20 pixels
```

#### Per-Object Motion Vectors (prerequisite)

Currently only camera motion is tracked. Need:
- Previous frame transforms per object
- Skinned mesh previous pose
- Output velocity in GBuffer pass

### 5.3 Auto-Exposure

**Priority:** Medium
**Effort:** 1-2 weeks

#### Technical Specification

```
Algorithm: Histogram-based luminance
Histogram: 256 bins (log luminance)
Adaptation: Temporal smoothing (eye adjust)
Range: Configurable min/max EV
```

### 5.4 Lens Effects

**Priority:** Low
**Effort:** 1 week

- Chromatic aberration
- Vignette
- Lens distortion
- Film grain

---

## Phase 6: Materials & Polish (4-6 weeks)

### 6.1 Extended Material Models

| Material | Effort | Priority | Use Case |
|----------|--------|----------|----------|
| Clearcoat | 1 week | High | Car paint, wet surfaces |
| Anisotropy | 1 week | Medium | Brushed metal, hair |
| Transmission | 1 week | Medium | Glass, thin materials |
| SSS | 2 weeks | Medium | Skin, wax, leaves |
| Cloth | 1 week | Low | Fabric shading |
| Hair | 2 weeks | Low | Character hair |

### 6.2 Specular AA (Toksvig)

**Priority:** High (improves TAA quality)
**Effort:** 2-3 days

From antialiasing.md: "Specular AA (Toksvig / normal filtering / roughness boost based on normal variance)"

```wgsl
fn specular_aa_roughness(roughness: f32, normal_variance: f32) -> f32 {
    // Toksvig factor: boost roughness based on normal map variance
    let kappa = normal_variance;
    let adjusted = sqrt(roughness * roughness + kappa);
    return clamp(adjusted, roughness, 1.0);
}
```

### 6.3 Order-Independent Transparency

**Priority:** Medium (from SIGGRAPH 2025)
**Effort:** 2 weeks

Based on Activision's AVBOIT (Adaptive Voxel-Based OIT):
- Handles particles, glass, foliage
- Better than per-pixel linked lists
- WebGPU compatible

### 6.4 Quality of Life

- Shader hot-reload
- GPU profiler integration
- RenderDoc markers
- Debug visualization suite

---

## Phase 7: Future (Post-AAA)

### 7.1 Temporal Upscaling 

**Priority:** Future
**Effort:** 4-6 weeks
**Dependencies:** Robust TAA (✅)

- Render at 50-75% resolution
- Reconstruct to native
- Better than simple TAA upscale

### 7.2 FSR/DLSS Integration

**Priority:** Future (platform-dependent)

- FSR 2.0+ for AMD
- DLSS for NVIDIA (native only)
- Pluggable architecture

### 7.3 Meshlet-Based Rendering

**Priority:** Future
**Effort:** 6-8 weeks

From render-capability-spec.md:
- Cluster/meshlet geometry
- Per-meshlet culling
- Optional mesh shader path (Tier 2)

### 7.4 Texture Streaming

**Priority:** Future
**Effort:** 4-6 weeks

From render-capability-spec.md:
- Software feedback buffer (bitset)
- Ring buffer for readback
- Virtual texturing lite

### 7.5 Hybrid GI

**Priority:** Future (dynamic GI)

Inspired by idTech8 (SIGGRAPH 2025):
- Software ray tracing fallback
- Radiance caching
- Screen-space GI as base

---

## Memory Budget (1080p)

| Feature | Memory | Phase |
|---------|--------|-------|
| Current baseline | ~150 MB | ✅ |
| + CSM (4 cascades) | +64 MB | 2 |
| + HiZ pyramid | +8 MB | 2 |
| + SSR buffers | +16 MB | 2 |
| + Clustered buffers | +10 MB | 3 |
| + Volumetric froxels | +20 MB | 4 |
| + DOF/MB buffers | +16 MB | 5 |
| **Total (Phase 5)** | **~284 MB** | |

---

## Timeline Summary

| Phase | Duration | Key Deliverables |
|-------|----------|------------------|
| **2** | 4-6 weeks | CSM, HiZ, SSR, Shadow Atlas |
| **3** | 4-6 weeks | Occlusion culling, Clustered lighting |
| **4** | 4-6 weeks | Volumetric lighting, Atmosphere |
| **5** | 4-6 weeks | DOF, Motion blur, Auto-exposure |
| **6** | 4-6 weeks | Extended materials, OIT, Polish |
| **7** | 8-12 weeks | Temporal upscaling, meshlets, Streaming (future) |

**Total Phases 2-6:** 20-30 weeks (5-7 months)

---

## Success Metrics

### Phase 2 Complete
- [ ] CSM with 4 cascades, smooth transitions
- [ ] SSR on smooth surfaces, IBL fallback
- [ ] Multiple shadow-casting lights

### Phase 3 Complete
- [ ] 10,000 lights at 30 FPS
- [ ] HiZ occlusion reducing overdraw 50%+

### Phase 4 Complete
- [ ] Volumetric god rays through geometry
- [ ] Atmospheric perspective on distant objects

### Phase 5 Complete
- [ ] Cinematic DOF with bokeh
- [ ] Motion blur on fast movement
- [ ] Auto-exposure adapting to scene

### Phase 6 Complete
- [ ] Clearcoat, anisotropy materials
- [ ] Order-independent transparency
- [ ] Full debug visualization suite

---

## References

### Research Documents
- `devlog/research/render-capability-spec.md`
- `devlog/research/renderer-gap-analysis.md`
- `devlog/research/antialiasing.md`
- `devlog/research/taa-research.md`

### External Sources
- [SIGGRAPH 2025 Advances in Real-Time Rendering](https://advances.realtimerendering.com/s2025/index.html)
- Narkowicz and Costa, SIGGRAPH 2025 course - Stochastic many-light
- [idTech8 GI](https://advances.realtimerendering.com/s2025/) - Fast dynamic GI
- [HypeHype Stochastic Lighting](https://advances.realtimerendering.com/s2025/) - Tile-based sampling
- [WebGPU Status](https://web.dev/blog/webgpu-supported-major-browsers) - Browser support 2025

---

*Document Version: 1.0*
*Created: January 2026*
*Next Review: After Phase 2 completion*
