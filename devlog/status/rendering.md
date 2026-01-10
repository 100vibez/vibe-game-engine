# Rendering Engine - Current Status

Production-ready AAA rendering foundation with PBR, IBL, shadows, and post-processing.

**Status:** Complete - GPU-driven architecture ready

---

## Feature Status

### Core Rendering

| Feature | Status | Notes |
|---------|--------|-------|
| Forward PBR | Complete | Cook-Torrance BRDF |
| HDR Pipeline | Complete | Full HDR workflow |
| Multi-light | Complete | Up to 100 lights |

### Lighting

| Feature | Status | Notes |
|---------|--------|-------|
| Directional Lights | Complete | 4 max, with shadows |
| Point Lights | Complete | 64 max |
| Spot Lights | Complete | 32 max |
| IBL | Complete | GPU-based, <1s startup |

### Shadows

| Feature | Status | Notes |
|---------|--------|-------|
| Shadow Mapping | Complete | 2048×2048, PCF filtering |
| Contact Shadows | Complete | Screen-space ray marching |

### Post-Processing

| Feature | Status | Notes |
|---------|--------|-------|
| TAA | Complete | Compute shader, history clipping |
| SSAO | Complete | 16-64 samples |
| Bloom | Complete | 5 mip levels |
| Tone Mapping | Complete | 5 operators |
| FXAA | Complete | 3 quality levels |
| Fog | Complete | Linear/Exp/Exp² + height |

### Materials

| Feature | Status | Notes |
|---------|--------|-------|
| Metallic-Roughness | Complete | glTF 2.0 compatible |
| Normal Maps | Complete | Tangent-space |
| Emissive | Complete | HDR support |
| Alpha Cutoff | Complete | Mask mode |

### GPU-Driven Architecture

| Feature | Status | Notes |
|---------|--------|-------|
| Render Graph | Complete | Automatic barriers, aliasing |
| GPU Scene Buffers | Complete | 100K+ objects |
| GPU Frustum Culling | Complete | Compute shader |
| Indirect Drawing | Complete | Single draw call |

---

## Pipeline

```
HDR Scene → TAA → Bloom → Tonemapping → FXAA → Output
```

---

## Key Files

```
crates/vibe-renderer/src/
├── pbr/            # PBR pipeline and materials
├── taa/            # Temporal anti-aliasing
├── graph/          # Render graph system
├── scene/          # GPU scene management
├── culling/        # GPU frustum culling
├── fog.rs          # Fog system
├── ssao.rs         # Ambient occlusion
├── bloom.rs        # Bloom effect
├── fxaa.rs         # Anti-aliasing
└── contact_shadows.rs
```

---

## Not Yet Implemented

| Feature | Priority |
|---------|----------|
| SSR (Screen-Space Reflections) | High |
| Volumetric Lighting | High |
| Clustered Lighting | High |
| Cascaded Shadow Maps | Medium |

See [roadmap/rendering.md](../roadmap/rendering.md) for details.

---

*Last Updated: January 2026*
