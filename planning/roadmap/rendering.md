# Rendering Engine Roadmap

**Goal:** Build a state-of-the-art, fully configurable real-time rendering engine that competes with AAA game engines.

**Target:** Feature parity with Unreal Engine 5, Unity HDRP, and Godot 4.0 rendering capabilities.

---

## Current State (January 2026)

### Completed Features ✅

- [x] Forward PBR Pipeline (Cook-Torrance BRDF)
- [x] Multi-light support (Directional, Point, Spot)
- [x] Shadow Mapping with PCF
- [x] Image-Based Lighting (GPU compute)
- [x] Post-Processing (SSAO, Bloom, Tone Mapping, FXAA)
- [x] Normal Mapping
- [x] HDR Rendering
- [x] Skybox System

### Current Limitations

- No temporal effects (TAA, motion blur)
- No screen-space reflections
- No volumetric effects
- Limited light count (not clustered)
- No LOD system
- No GPU-driven rendering

---

## Phase 1: Visual Quality (Q1 2026) ✅ COMPLETE

**Focus:** Improve visual fidelity to match modern game engines.

### 1.1 Temporal Anti-Aliasing (TAA) ✅ COMPLETE
**Priority:** High | **Effort:** Medium | **Completed:** January 2026

- [x] Jittered projection matrix (Halton 2,3 sequence)
- [x] Motion vector generation (Rg16Float buffer)
- [x] History buffer with reprojection (ping-pong)
- [x] Neighborhood clamping (AABB + variance)
- [x] Sharpening pass (CAS optional)
- [x] Per-pixel velocity rejection

**Technical Approach:**
```
Frame N-1 History + Frame N + Motion Vectors → Blended Output
```

**References:**
- [Temporal Reprojection Anti-Aliasing (TRAA)](https://de45xmedrsdbp.cloudfront.net/Resources/files/TemporalAA_small-59732822.pdf)
- [High Quality Temporal Supersampling](https://advances.realtimerendering.com/s2014/index.html)

### 1.2 Screen-Space Reflections (SSR)
**Priority:** High | **Effort:** Medium | **Dependencies:** ✅ TAA Ready

- [ ] Hierarchical ray marching
- [ ] Roughness-based cone tracing
- [ ] Temporal filtering
- [ ] Fallback to IBL
- [ ] Contact hardening

**Quality Levels:**
| Level | Ray Steps | Max Distance |
|-------|-----------|--------------|
| Low | 16 | 50m |
| Medium | 32 | 100m |
| High | 64 | 200m |
| Ultra | 128 | 500m |

### 1.3 Contact Shadows ✅ COMPLETE
**Priority:** Medium | **Effort:** Low | **Completed:** January 2026

- [x] Screen-space ray marching
- [x] Short-range only (0.3-1.0m configurable)
- [x] Per-light contact shadows
- [x] Quality presets (4-16 steps)

### 1.4 Improved Shadow Quality
**Priority:** Medium | **Effort:** Medium

- [ ] Cascaded Shadow Maps (proper implementation)
- [ ] Variance Shadow Maps (VSM)
- [ ] PCSS (Percentage-Closer Soft Shadows)
- [ ] Contact-hardening shadows
- [ ] Per-object shadow bias

---

## Phase 2: Atmospheric Effects (Q2 2026)

**Focus:** Environmental and atmospheric rendering.

### 2.0 Fog System ✅ COMPLETE
**Priority:** Medium | **Effort:** Low | **Completed:** January 2026

- [x] Height-based exponential fog
- [x] Distance-based fog (Linear, Exp, Exp²)
- [x] Fog color and density controls
- [x] Integration with PBR lighting
- [x] Fog demo example

### 2.1 Volumetric Lighting
**Priority:** High | **Effort:** Medium | **Dependencies:** ✅ TAA Ready

- [ ] Froxel-based volumetric fog
- [ ] God rays / light shafts
- [ ] Temporal reprojection
- [ ] Multiple scattering approximation
- [ ] Height fog
- [ ] Directional inscattering

**Technical Approach:**
```
┌─────────────────────────────────────────────┐
│         Volumetric Lighting Pipeline         │
├─────────────────────────────────────────────┤
│  Froxel Grid → Light Injection → Scattering │
│       ↓              ↓              ↓       │
│  3D Texture    Per-froxel     Ray March     │
│  (160×90×64)   Light Accum    Integration   │
└─────────────────────────────────────────────┘
```

### 2.2 Atmospheric Scattering
**Priority:** Medium | **Effort:** High

- [ ] Rayleigh scattering (sky blue)
- [ ] Mie scattering (sun haze)
- [ ] Multiple scattering LUT
- [ ] Aerial perspective
- [ ] Time-of-day system
- [ ] Moon and stars

**References:**
- [A Scalable and Production Ready Sky and Atmosphere Rendering Technique](https://sebh.github.io/publications/egsr2020.pdf)

### 2.3 Cloud Rendering
**Priority:** Low | **Effort:** High

- [ ] Volumetric clouds
- [ ] Ray-marched cloud density
- [ ] Multiple scattering
- [ ] Cloud shadows
- [ ] Weather system integration

---

## Phase 3: Advanced Lighting (Q3 2026)

**Focus:** Scalable lighting for complex scenes.

### 3.1 Clustered Forward Rendering
**Priority:** High | **Effort:** High

- [ ] 3D cluster grid (tile × tile × depth)
- [ ] GPU light culling compute shader
- [ ] Per-cluster light lists
- [ ] Support 1000+ dynamic lights
- [ ] Decal support

**Architecture:**
```
┌─────────────────────────────────────────────────────────┐
│              Clustered Lighting Pipeline                 │
├─────────────────────────────────────────────────────────┤
│                                                         │
│  1. Build Clusters    2. Cull Lights    3. Shade       │
│  ┌─────────────┐     ┌─────────────┐   ┌─────────────┐ │
│  │ Divide view │     │ Test light  │   │ Only sample │ │
│  │ into 3D     │────▶│ vs cluster  │──▶│ lights in   │ │
│  │ clusters    │     │ bounds      │   │ this cluster│ │
│  └─────────────┘     └─────────────┘   └─────────────┘ │
│                                                         │
└─────────────────────────────────────────────────────────┘
```

### 3.2 Global Illumination
**Priority:** Medium | **Effort:** Very High

**Option A: Screen-Space GI (SSGI)**
- [ ] Screen-space ray tracing
- [ ] Temporal accumulation
- [ ] Denoising

**Option B: Voxel GI**
- [ ] Scene voxelization
- [ ] Cone tracing
- [ ] Dynamic updates

**Option C: Light Probes (Simpler)**
- [ ] Irradiance probe grid
- [ ] Reflection probes
- [ ] Probe blending

### 3.3 Area Lights
**Priority:** Medium | **Effort:** Medium

- [ ] Rectangular area lights
- [ ] Spherical area lights
- [ ] Line/tube lights
- [ ] LTC (Linearly Transformed Cosines)
- [ ] Textured area lights

---

## Phase 4: Material Enhancements (Q4 2026)

**Focus:** Advanced material models for diverse surfaces.

### 4.1 Extended Material Model
**Priority:** High | **Effort:** Medium

- [ ] **Clearcoat** - Car paint, lacquered wood
- [ ] **Anisotropy** - Brushed metal, hair
- [ ] **Sheen** - Fabric, cloth
- [ ] **Iridescence** - Soap bubbles, oil slicks
- [ ] **Thin film** - Metallic flakes

### 4.2 Subsurface Scattering
**Priority:** Medium | **Effort:** High

- [ ] Pre-integrated SSS
- [ ] Separable SSS
- [ ] Burley normalized diffusion
- [ ] Transmission
- [ ] Skin, wax, marble, foliage

### 4.3 Transparency & Refraction
**Priority:** Medium | **Effort:** Medium

- [ ] Alpha blending (sorted)
- [ ] Order-independent transparency (OIT)
- [ ] Screen-space refraction
- [ ] Absorption (colored glass)
- [ ] Caustics (optional)

### 4.4 Parallax Occlusion Mapping
**Priority:** Low | **Effort:** Low

- [ ] Height map parallax
- [ ] Self-shadowing
- [ ] Silhouette clipping

---

## Phase 5: Performance & Scalability (2027)

**Focus:** GPU-driven rendering and optimization.

### 5.1 GPU-Driven Rendering
**Priority:** High | **Effort:** Very High

- [ ] Indirect draw calls
- [ ] GPU culling (frustum, occlusion)
- [ ] Multi-draw indirect
- [ ] Bindless textures
- [ ] Persistent mapped buffers

### 5.2 LOD System
**Priority:** High | **Effort:** Medium

- [ ] Automatic LOD generation
- [ ] Screen-space error metric
- [ ] Smooth LOD transitions (dithering)
- [ ] Imposters for distant objects
- [ ] HLOD (Hierarchical LOD)

### 5.3 Occlusion Culling
**Priority:** Medium | **Effort:** High

- [ ] Hierarchical Z-buffer (Hi-Z)
- [ ] GPU occlusion queries
- [ ] Software occlusion culling
- [ ] Portal-based culling (indoor)

### 5.4 Mesh Shaders (Future)
**Priority:** Low | **Effort:** Very High

- [ ] Mesh shader pipeline
- [ ] Meshlet generation
- [ ] GPU tessellation
- [ ] Nanite-style virtualized geometry

---

## Phase 6: Ray Tracing (2027+)

**Focus:** Hardware ray tracing when widely available.

### 6.1 Ray-Traced Shadows
- [ ] Hard shadows
- [ ] Soft shadows (area light sampling)
- [ ] Denoising

### 6.2 Ray-Traced Reflections
- [ ] Mirror reflections
- [ ] Glossy reflections
- [ ] Multi-bounce

### 6.3 Ray-Traced GI
- [ ] Indirect diffuse
- [ ] Indirect specular
- [ ] Real-time path tracing (preview)

---

## Quality Presets

### Target Frame Rates

| Preset | Target | Hardware |
|--------|--------|----------|
| Low | 60 FPS | Integrated GPU, Mobile |
| Medium | 60 FPS | GTX 1060 / RX 580 |
| High | 60 FPS | RTX 3060 / RX 6700 |
| Ultra | 60 FPS | RTX 4080 / RX 7900 |
| Cinematic | 30 FPS | Any high-end GPU |

### Feature Matrix

| Feature | Low | Medium | High | Ultra |
|---------|-----|--------|------|-------|
| Shadows | 1024, Hard | 2048, PCF 3×3 | 2048, PCF 5×5 | 4096, PCSS |
| SSAO | Off | 16 samples | 32 samples | 64 samples |
| SSR | Off | Off | Medium | High |
| Volumetrics | Off | Low | Medium | High |
| TAA | Off | On | On | On |
| Bloom | Low | Medium | High | Ultra |
| GI | None | Probes | SSGI | Full |

---

## Comparison with AAA Engines

| Feature | Vibe (Current) | Vibe (Target) | UE5 | Unity HDRP |
|---------|----------------|---------------|-----|------------|
| PBR | ✅ | ✅ | ✅ | ✅ |
| IBL | ✅ | ✅ | ✅ | ✅ |
| Shadows | PCF | PCSS/VSM | Virtual SM | Cascade |
| TAA | ❌ | ✅ | TSR | TAA |
| SSR | ❌ | ✅ | Lumen | SSR |
| Volumetrics | ❌ | ✅ | ✅ | ✅ |
| GI | ❌ | ✅ | Lumen | Light Probes |
| Clustered | ❌ | ✅ | ✅ | ✅ |
| GPU-Driven | ❌ | ✅ | Nanite | SRP Batcher |
| Ray Tracing | ❌ | ✅ | ✅ | ✅ |

---

## Implementation Priority

### Immediate (Next 2 Months)

1. **TAA** - Foundational for other effects
2. **SSR** - High visual impact
3. **Contact Shadows** - Easy win
4. **Fog** - Atmospheric depth

### Short-Term (3-6 Months)

1. **Volumetric Lighting** - Dramatic visuals
2. **Clustered Lighting** - Scalability
3. **Improved CSM** - Better outdoor shadows
4. **Clearcoat/Anisotropy** - Material variety

### Medium-Term (6-12 Months)

1. **GPU-Driven Rendering** - Performance
2. **LOD System** - Large scenes
3. **SSGI** - Indirect lighting
4. **SSS** - Character rendering

### Long-Term (12+ Months)

1. **Atmospheric Scattering** - Full sky system
2. **Ray Tracing** - When hardware ready
3. **Mesh Shaders** - Next-gen geometry
4. **Clouds** - Full volumetric clouds

---

## Success Metrics

| Metric | Current | Target |
|--------|---------|--------|
| Draw calls/frame | ~1000 | 100 (batched) |
| Lights supported | 100 | 10,000+ |
| Shadow cascades | 1 | 4 |
| GI method | IBL only | Real-time GI |
| Max resolution | 4K | 8K+ |
| VR support | None | 90 FPS stereo |

---

## References

### Engine Studies
- [Unreal Engine 5 Rendering](https://docs.unrealengine.com/5.0/en-US/RenderingAndGraphics/)
- [Unity HDRP](https://docs.unity3d.com/Packages/com.unity.render-pipelines.high-definition@latest)
- [Godot 4 Vulkan Renderer](https://godotengine.org/article/vulkan-progress-report-1)

### Research Papers
- [A Survey of Efficient Representations for Independent Unit Vectors](https://jcgt.org/published/0003/02/01/)
- [Tiled and Clustered Shading](https://www.cse.chalmers.se/~uMDiff/SIGGRAPH2012Course/ClusteredShading.pdf)
- [Temporal Reprojection Anti-Aliasing](https://de45xmedrsdbp.cloudfront.net/Resources/files/TemporalAA_small-59732822.pdf)

### Industry Presentations
- [SIGGRAPH Advances in Real-Time Rendering](https://advances.realtimerendering.com/)
- [GDC Rendering Talks](https://gdcvault.com/browse/gdc-22/?categories=2447)

---

*Last Updated: January 2026*
*Review: Quarterly*
