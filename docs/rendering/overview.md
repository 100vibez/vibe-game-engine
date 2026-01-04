# Rendering Engine Overview

Vibe Engine features a modern, GPU-accelerated rendering pipeline built on WebGPU (via wgpu). The renderer is designed for physically-based rendering (PBR) with support for advanced lighting, shadows, and post-processing effects.

## Architecture

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                           Vibe Rendering Pipeline                            │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐    ┌─────────────┐  │
│  │   Shadow    │    │   Forward   │    │   Skybox    │    │    Post-    │  │
│  │    Pass     │───▶│  PBR Pass   │───▶│    Pass     │───▶│  Processing │  │
│  └─────────────┘    └─────────────┘    └─────────────┘    └─────────────┘  │
│        │                  │                  │                  │          │
│        ▼                  ▼                  ▼                  ▼          │
│  ┌───────────┐      ┌───────────┐      ┌───────────┐      ┌───────────┐   │
│  │  Depth    │      │    HDR    │      │  Cube Map │      │   Final   │   │
│  │  Buffer   │      │  Buffer   │      │  Sampling │      │  Output   │   │
│  └───────────┘      └───────────┘      └───────────┘      └───────────┘   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Core Components

### 1. Render Context

The `RenderContext` manages the WebGPU device, queue, and surface configuration:

```rust
use vibe_renderer::RenderContext;

// Created automatically by the engine
let context = RenderContext::new(&window).await?;
```

### 2. Pipeline System

Vibe uses specialized pipelines for different rendering tasks:

| Pipeline | Purpose | Shader |
|----------|---------|--------|
| **PBR Forward** | Main lighting with Cook-Torrance BRDF | `pbr_forward.wgsl` |
| **Shadow** | Depth-only rendering for shadow maps | `shadow.wgsl` |
| **Skybox** | Environment background rendering | `skybox.wgsl` |
| **Unlit** | Simple color rendering (debug, UI) | `unlit.wgsl` |
| **Post-Process** | HDR processing, bloom, tone mapping | `tonemapping.wgsl` |

### 3. Bind Group Layout

The renderer uses 6 bind groups for efficient resource binding:

| Group | Contents | Update Frequency |
|-------|----------|------------------|
| 0 | Camera uniforms | Per-frame |
| 1 | Lighting uniforms | Per-frame |
| 2 | Model/Material uniforms | Per-object |
| 3 | Shadow data + texture | Per-frame |
| 4 | Material textures | Per-material |
| 5 | IBL textures (BRDF, Irradiance, Prefilter) | Per-scene |

## Rendering Features

### Physically-Based Rendering (PBR)

- **Cook-Torrance BRDF** with GGX/Trowbridge-Reitz distribution
- **Metallic-Roughness workflow** (glTF 2.0 compatible)
- **Energy conservation** via Fresnel-Schlick approximation
- **HDR rendering** with 32-bit float render targets

### Lighting System

- **Directional lights** (up to 4) - Sun, moon, global illumination
- **Point lights** (up to 64) - Local light sources with attenuation
- **Spot lights** (up to 32) - Focused beams with cone falloff
- **Ambient light** - Global fill lighting
- **Image-Based Lighting (IBL)** - Environment reflections and diffuse

### Shadow System

- **Shadow mapping** with configurable resolution (default 2048x2048)
- **PCF filtering** with 4 quality levels (Hard, Low, Medium, High)
- **Cascaded Shadow Maps** for large outdoor scenes
- **Configurable bias** to eliminate shadow acne

### Post-Processing Stack

1. **SSAO** - Screen-space ambient occlusion
2. **Bloom** - HDR glow effect with progressive blur
3. **Tone Mapping** - 5 operators (ACES, Reinhard, Uncharted 2, etc.)
4. **FXAA** - Fast approximate anti-aliasing
5. **Gamma Correction** - sRGB output conversion

### Material System

- **Base color** (albedo) with texture support
- **Metallic-Roughness** maps (glTF convention)
- **Normal maps** with tangent-space support
- **Emissive** maps for self-illumination
- **Ambient occlusion** maps
- **Alpha cutoff** for transparency/foliage

## GPU Compute Features

IBL texture generation runs entirely on GPU compute shaders:

- **BRDF LUT** - 256x256, 1024 samples/pixel
- **Irradiance Map** - 32x32 per face, 256 samples/pixel
- **Prefilter Map** - 128x128 base, 5 mip levels, 256-512 samples/pixel

This enables sub-second startup times compared to CPU-based generation.

## Quality Presets

```rust
use vibe_renderer::QualityPreset;

// Available presets
QualityPreset::Low      // Mobile, integrated GPUs
QualityPreset::Medium   // Mid-range hardware
QualityPreset::High     // Desktop GPUs
QualityPreset::Ultra    // High-end hardware
```

Each preset adjusts:
- Shadow map resolution and PCF quality
- SSAO sample count and radius
- Bloom mip levels
- Anti-aliasing method

## Shader Architecture

All shaders are written in **WGSL** (WebGPU Shading Language):

```
crates/vibe-renderer/src/shaders/
├── pbr_forward.wgsl      # Main PBR lighting (~1000 lines)
├── shadow.wgsl           # Depth-only rendering
├── skybox.wgsl           # Cube map sampling
├── bloom.wgsl            # HDR bloom extraction
├── tonemapping.wgsl      # Tone mapping operators
├── ssao.wgsl             # Ambient occlusion
├── ssao_blur.wgsl        # AO bilateral blur
├── fxaa.wgsl             # Anti-aliasing
├── unlit.wgsl            # Simple color
└── textured.wgsl         # Basic texturing
```

## GPU Compatibility

Vibe is designed to run on a wide range of GPUs by carefully selecting texture formats and avoiding features that lack universal support.

### Texture Format Selection

WebGPU doesn't guarantee all texture formats support all usage flags. In particular, **storage texture** support varies significantly.

**Guaranteed Storage Formats** (safe for compute shader output):
- `Rgba8Unorm`, `Rgba8Snorm`, `Rgba8Uint`, `Rgba8Sint`
- `Rgba16Uint`, `Rgba16Sint`, `Rgba16Float` ✅
- `R32Uint`, `R32Sint`, `R32Float` ✅
- `Rg32Uint`, `Rg32Sint`, `Rg32Float` ✅
- `Rgba32Uint`, `Rgba32Sint`, `Rgba32Float` ✅

**NOT Guaranteed for Storage**:
- `Rg16Float` ❌ (works as render attachment, not storage)
- `Rg8Unorm` ❌
- Most other 2-channel or 1-channel formats

### Our Design Decisions

| Use Case | Format | Why |
|----------|--------|-----|
| HDR Color (storage) | `Rgba16Float` | Guaranteed storage support |
| TAA Moments (storage) | `Rgba16Float` | Stores E[Y], E[Y²] in .xy; guaranteed |
| Motion Vectors | `Rg16Float` | Render attachment only, not storage |
| Linear Depth | `R32Float` | Render attachment only, not storage |
| Normal Buffer | `Rgba16Float` | Render attachment; storage not needed |

**Key Insight**: When data is written by a render pass (GBuffer), storage support isn't needed. Only compute shader outputs require storage-compatible formats.

### Runtime Format Detection

```rust
use vibe_renderer::texture_formats;

// Check if a format supports storage write on this device
if texture_formats::supports_storage_write(&device, wgpu::TextureFormat::Rg16Float) {
    // Use optimal format
} else {
    // Fall back to Rgba16Float
}
```

### Platform Notes

| Platform | Notes |
|----------|-------|
| macOS/Metal | Generally good format support |
| Windows/D3D12 | Wide format support |
| Windows/Vulkan | Good support, varies by driver |
| Linux/Vulkan | Good support, varies by driver |
| WebGPU (browser) | Most restrictive; stick to guaranteed formats |
| Mobile | Often limited; prefer guaranteed formats |

## Performance Considerations

### GPU Memory

| Resource | Size | Format |
|----------|------|--------|
| HDR Render Target | Screen × 8 bytes | RGBA16Float |
| Depth Buffer | Screen × 4 bytes | Depth32Float |
| Shadow Map | 2048² × 4 bytes = 16MB | Depth32Float |
| BRDF LUT | 256² × 4 bytes = 256KB | RG16Float |
| Irradiance Map | 32² × 6 × 8 bytes = 48KB | RGBA16Float |
| Prefilter Map | ~1.3MB (with mips) | RGBA16Float |
| TAA Buffers (1080p) | ~122 MB | See TAA section |

### Draw Call Optimization

- Materials are batched by pipeline state
- Textures are bound per-material, not per-object
- Uniform buffers use dynamic offsets for instancing

## Integration Example

```rust
use vibe_engine::prelude::*;

fn main() {
    Game::new()
        .title("My Game")
        .window_size(1920, 1080)
        .with_quality(QualityPreset::High)
        .run();
}
```

## Further Reading

- [PBR Pipeline](pbr-pipeline.md) - Detailed PBR implementation
- [Image-Based Lighting](ibl.md) - IBL system documentation
- [Post-Processing](post-processing.md) - Post-processing effects
- [Shadows](shadows.md) - Shadow mapping system
- [Materials](materials.md) - Material system reference
