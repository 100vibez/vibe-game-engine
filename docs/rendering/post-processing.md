# Post-Processing Pipeline

Vibe Engine features a comprehensive post-processing pipeline that transforms raw HDR rendered output into the final displayed image. The pipeline includes ambient occlusion, bloom, tone mapping, anti-aliasing, and color correction.

## Pipeline Overview

```
┌─────────────────────────────────────────────────────────────────────────────────────────┐
│                          Post-Processing Pipeline Flow                                   │
├─────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                         │
│  HDR Scene    SSR       TAA       SSAO      Bloom      Tone Map   FXAA    Gamma  Final │
│  ────────▶ ────────▶ ────────▶ ────────▶ ────────▶ ────────▶ ────────▶ ────────▶ ────▶│
│                                                                                         │
│  RGBA16F   Screen    Temporal   Depth     HDR Glow    LDR       Smooth   sRGB   Display│
│  Buffer    Reflect   Resolve    Buffer    Extract     Output    Edges    Output        │
│                                                                                         │
└─────────────────────────────────────────────────────────────────────────────────────────┘
```

## HDR Rendering

All scene rendering happens in HDR (High Dynamic Range):

| Buffer | Format | Purpose |
|--------|--------|---------|
| Color | RGBA16Float | HDR scene colors |
| Depth | Depth32Float | Z-buffer for effects |

HDR allows:
- Bright light sources exceeding 1.0
- Accurate bloom from bright areas
- Better color precision in dark areas
- Proper exposure control

## Screen-Space Ambient Occlusion (SSAO)

SSAO adds soft contact shadows where surfaces meet, improving depth perception.

### Algorithm

1. Sample depth buffer in hemisphere around each pixel
2. Compare depths to detect occlusion
3. Accumulate occlusion factor
4. Apply bilateral blur to reduce noise

### Configuration

```rust
use vibe_renderer::SsaoSettings;

let ssao = SsaoSettings {
    enabled: true,
    radius: 0.5,           // World-space radius
    bias: 0.025,           // Depth bias
    intensity: 1.0,        // Effect strength
    sample_count: 32,      // Samples per pixel
    blur_radius: 4,        // Blur kernel size
};
```

### Quality Presets

| Preset | Samples | Blur | Performance |
|--------|---------|------|-------------|
| Low | 16 | 2 | Fast |
| Medium | 32 | 4 | Balanced |
| High | 64 | 4 | Quality |

### Shader Overview

```wgsl
@fragment
fn ssao_main(in: VertexOutput) -> @location(0) f32 {
    let origin = reconstruct_position(in.uv);
    let normal = get_normal(in.uv);

    var occlusion = 0.0;
    for (var i = 0u; i < SAMPLE_COUNT; i++) {
        let sample_pos = origin + get_hemisphere_sample(i, normal) * radius;
        let sample_depth = project_and_sample_depth(sample_pos);

        let range_check = smoothstep(0.0, 1.0, radius / abs(origin.z - sample_depth));
        occlusion += select(0.0, 1.0, sample_depth >= sample_pos.z + bias) * range_check;
    }

    return 1.0 - (occlusion / f32(SAMPLE_COUNT)) * intensity;
}
```

## Bloom

Bloom creates a glow effect around bright areas, simulating how bright lights appear to the human eye and camera sensors.

### Multi-Pass Algorithm

Based on Call of Duty: Advanced Warfare (SIGGRAPH 2014):

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                           Bloom Pipeline                                     │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  HDR Input    Threshold    Downsample Chain    Upsample Chain    Combine   │
│  ────────────▶──────────▶──────────────────▶──────────────────▶──────────▶│
│                                                                             │
│              Extract     Mip 0 → 1 → 2 → 3 → 4    4 → 3 → 2 → 1 → 0       │
│              Bright      Progressive blur          Progressive blend        │
│              Pixels      (13-tap Karis avg)        (9-tap tent filter)     │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Configuration

```rust
use vibe_renderer::BloomSettings;

let bloom = BloomSettings {
    enabled: true,
    threshold: 1.0,        // Brightness threshold
    intensity: 0.5,        // Final blend strength
    mip_levels: 5,         // Blur iterations
    filter_radius: 0.005,  // Blur spread
};
```

### Anti-Firefly (Karis Average)

The downsample pass uses a weighted average to prevent bright pixels from causing flickering:

```wgsl
fn karis_average(color: vec3<f32>) -> f32 {
    let luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
    return 1.0 / (1.0 + luma);
}

// 13-tap downsample with Karis weighting
fn downsample_13tap(uv: vec2<f32>) -> vec3<f32> {
    // Sample pattern: 4 corner samples + 4 edge samples + 1 center
    // Weight by inverse luminance to reduce fireflies
    // ...
}
```

## Tone Mapping

Tone mapping compresses HDR values to displayable LDR range [0, 1].

### Available Operators

| Operator | Description | Best For |
|----------|-------------|----------|
| **ACES Filmic** | Industry standard, good contrast | General use (default) |
| Reinhard | Simple, soft look | Soft lighting |
| Reinhard Extended | With white point control | Outdoor scenes |
| Uncharted 2 | Filmic, warm colors | Cinematic |
| Linear | No mapping (debug) | HDR displays |

### ACES Implementation

```wgsl
fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return saturate((x * (a * x + b)) / (x * (c * x + d) + e));
}
```

### Configuration

```rust
use vibe_renderer::{ToneMappingSettings, ToneMappingOperator};

let tonemapping = ToneMappingSettings {
    enabled: true,
    operator: ToneMappingOperator::AcesFilmic,
    exposure: 1.0,         // Pre-tonemap multiplier
    gamma: 2.2,            // Output gamma correction
    white_point: 4.0,      // For Reinhard Extended
};
```

## Temporal Anti-Aliasing (TAA)

TAA uses temporal accumulation across multiple frames to achieve high-quality anti-aliasing, especially effective for thin geometry and sub-pixel details. Vibe implements AAA-grade TAA based on techniques from Unreal Engine, RE Engine, and id Tech.

### How It Works

1. **Apply sub-pixel jitter** to projection matrix using Halton(2,3) sequence
2. **Render current frame** with jittered camera (writes motion vectors, depth, normals)
3. **Closest-depth velocity selection** - Use nearest depth in 2x2 for edge stability
4. **Reproject history** using motion vectors
5. **Disocclusion detection** - Check depth/normal changes between frames
6. **YCoCg variance clipping** - Clamp history in perceptual color space
7. **Adaptive blend** - Confidence-based feedback (5-95% history range)
8. **Update moments** - Track E[Y], E[Y²] for temporal variance bounds

### Architecture

TAA is implemented as a **compute shader** for better performance and flexibility:

```
┌──────────────────────────────────────────────────────────────────────────┐
│                         TAA Compute Pipeline                              │
├──────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│  Inputs (Group 0):              Outputs (Group 1):                       │
│  ├─ curr_color_hdr              ├─ out_color_hdr (storage)               │
│  ├─ curr_depth_lin              └─ out_moments (storage)                 │
│  ├─ curr_normal                                                          │
│  ├─ curr_motion                 Params (Group 2):                        │
│  ├─ curr_reactive               └─ TaaParams uniform                     │
│  ├─ hist_color_hdr                                                       │
│  ├─ hist_depth_lin              Workgroups: 8x8                          │
│  ├─ hist_normal                                                          │
│  └─ hist_moments                                                         │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
```

### Configuration

```rust
use vibe_renderer::TaaSettings;

// Balanced defaults
let taa = TaaSettings::default();

// Or customize
let taa = TaaSettings {
    enabled: true,
    jitter_samples: 8,
    // Adaptive feedback
    feedback_min: 0.05,          // Low confidence → more current frame
    feedback_max: 0.95,          // High confidence → more history
    motion_sensitivity: 0.10,    // Velocity rejection strength
    // Disocclusion
    depth_reject_rel: 0.01,      // Relative depth threshold
    normal_dot_min: 0.80,        // Normal similarity threshold
    // Variance clipping
    clip_k: 1.25,                // Neighborhood variance factor
    clip_k_hist: 1.75,           // Temporal moments factor
    luma_diff_scale: 2.0,        // Brightness sensitivity
    ..Default::default()
};
```

### Quality Presets

| Preset | Feedback Range | Motion Sens | Clip K | Use Case |
|--------|----------------|-------------|--------|----------|
| `performance()` | 0.10-0.85 | 0.20 | 1.0 | Fast convergence |
| `default()` | 0.05-0.95 | 0.10 | 1.25 | Balanced |
| `quality()` | 0.03-0.97 | 0.05 | 1.5 | Maximum AA |
| `anti_ghosting()` | 0.10-0.80 | 0.25 | 0.75 | Minimal ghosting |

### GPU Compatibility

TAA uses storage textures for compute output. Not all formats support storage binding:

| Texture | Format | Storage? | Notes |
|---------|--------|----------|-------|
| Color | `Rgba16Float` | ✅ Yes | Guaranteed |
| Moments | `Rgba16Float` | ✅ Yes | Uses .xy only |
| Motion | `Rg16Float` | ❌ No | Render attachment only |
| Depth | `R32Float` | ❌ No | Render attachment only |

**Key Design Decision**: Motion vectors, depth, and normals are written by the GBuffer render pass (not compute), so they don't need storage binding support.

### Memory Usage (1080p)

| Buffer | Format | Size | Count |
|--------|--------|------|-------|
| Color History | Rgba16Float | 16 MB | 2 |
| Depth History | R32Float | 8 MB | 2 |
| Normal History | Rgba16Float | 16 MB | 2 |
| Moments | Rgba16Float | 16 MB | 2 |
| Motion | Rg16Float | 8 MB | 1 |
| **Total** | | **~120 MB** | |

### Pipeline Position

TAA runs early in the post-processing chain, before bloom and tone mapping:

```
HDR Scene → TAA Resolve → Bloom → Tonemapping → FXAA → Output
            (compute)
```

### Tuning Guide

| Issue | Solution |
|-------|----------|
| **Ghosting** | Lower `feedback_max`, increase `motion_sensitivity`, lower `clip_k` |
| **Flickering** | Increase `feedback_min`, increase `clip_k` |
| **Edge trails** | Lower `depth_reject_rel`, lower `normal_dot_min` |
| **Highlight smearing** | Increase `luma_diff_scale` |

---

## Screen-Space Reflections (SSR)

SSR provides dynamic reflections of on-screen objects, complementing the static IBL (Image-Based Lighting) reflections. It's especially effective for reflective floors, water, and metallic surfaces.

### How It Works

1. **Reconstruct view-space position** from depth buffer at each pixel
2. **Calculate reflection direction** from surface normal
3. **Ray march in view-space** stepping along the reflection ray
4. **Test for intersection** by comparing ray depth with scene depth
5. **Binary search refinement** to find precise hit location
6. **Sample reflected color** and apply confidence-based blending

### Architecture

SSR runs as a compute shader at half resolution for performance:

```
┌──────────────────────────────────────────────────────────────────────────┐
│                         SSR Pipeline                                      │
├──────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│  Forward Pass (full-res)           SSR Compute (half-res)                │
│  ├─ HDR Color                      ├─ Read: Color, Depth, Normal         │
│  ├─ Depth                          ├─ View-space ray marching            │
│  └─ Normal + Roughness             └─ Output: Rgba16Float (color + conf) │
│                                                                          │
│  SSR Composite (full-res)          Final Pipeline                        │
│  ├─ Blend SSR with HDR scene       └─ TAA → Bloom → Tonemap → Output     │
│  └─ Roughness-based fallback to IBL                                      │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
```

### Configuration

```rust
use vibe_renderer::SsrSettings;

// Default balanced settings
let ssr = SsrSettings::default();

// Or customize
let ssr = SsrSettings {
    enabled: true,
    max_steps: 512,          // Ray march iterations
    max_distance: 100.0,     // Maximum ray distance (world units)
    stride: 0.1,             // Initial step size
    stride_multiplier: 1.02, // Adaptive stepping acceleration
    thickness: 0.5,          // Depth intersection tolerance
    ray_bias: 0.02,          // Self-intersection avoidance
    binary_search_steps: 8,  // Hit refinement iterations
    edge_fade_start: 0.8,    // Screen edge fadeout start
    intensity: 1.0,          // Global reflection intensity
};
```

### Quality Presets

| Preset | Max Steps | Stride | Binary Search | Use Case |
|--------|-----------|--------|---------------|----------|
| `performance()` | 256 | 0.2 | 4 | Fast, good for action games |
| `default()` | 512 | 0.1 | 8 | Balanced quality |
| `quality()` | 1024 | 0.05 | 16 | Maximum accuracy |

### Artifact Prevention

SSR includes multiple checks to prevent common artifacts:

| Check | Threshold | Purpose |
|-------|-----------|---------|
| Grazing origin angle | ndotv < 0.4 | Reject unstable reflections at surface edges |
| Grazing hit angle | hit_ndotr < 0.45 | Reject hits on curved surface silhouettes |
| Depth edge detection | variance > 0.02 | Reject hits at object boundaries |
| Backface rejection | dot(normal, -ray) < 0 | Reject hits on back-facing surfaces |
| Minimum hit distance | t > 0.5 | Prevent self-intersection |

### Memory Usage (1080p, half-res)

| Buffer | Format | Size |
|--------|--------|------|
| SSR Output | Rgba16Float (960×540) | ~4 MB |
| SSR Composite | Rgba16Float (1920×1080) | ~16 MB |
| **Total** | | **~20 MB** |

### Limitations

SSR can only reflect what's visible on screen:
- Objects behind the camera won't be reflected
- Objects outside the screen edges won't be reflected
- Rough surfaces fall back to IBL reflections (roughness-based blending)

### Tuning Guide

| Issue | Solution |
|-------|----------|
| **Missing reflections** | Increase `max_steps`, decrease `stride` |
| **Spiky artifacts on spheres** | Built-in grazing angle rejection handles this |
| **Reflections cut off at edges** | Lower `edge_fade_start` |
| **Performance issues** | Use `SsrSettings::performance()` preset |

---

## Anti-Aliasing (FXAA)

Fast Approximate Anti-Aliasing smooths jagged edges in screen space. Vibe uses a production-grade FXAA 3.x implementation based on Timothy Lottes' NVIDIA algorithm.

### How It Works

1. **Sample diagonal neighbors** (NW, NE, SW, SE) around each pixel
2. **Compute luminance** for edge detection using Rec. 709 coefficients
3. **Early exit** if local contrast is below threshold (no edge)
4. **Calculate edge direction** from luma gradients perpendicular to the edge
5. **Sample along edge** at two passes (inner 1/3, 2/3 and outer 0, 1)
6. **Luma containment check** - if blended result exceeds local range, use inner sample only

### Algorithm Details

```wgsl
// Edge direction from diagonal luma gradients
var dir = vec2<f32>(
    -((l_nw + l_ne) - (l_sw + l_se)),  // Horizontal gradient
     ((l_nw + l_sw) - (l_ne + l_se))   // Vertical gradient
);

// Normalize direction with span clamping
let dir_reduce = max(luma_sum * (0.25 * 0.5) * subpixel_quality, 1e-6);
let rcp_dir_min = 1.0 / (min(abs(dir.x), abs(dir.y)) + dir_reduce);
dir = clamp(dir * rcp_dir_min, vec2(-span_max), vec2(span_max)) * texel_size;

// Two-pass sampling along edge
let rgb_a = 0.5 * (sample(uv + dir * (1/3 - 0.5)) + sample(uv + dir * (2/3 - 0.5)));
let rgb_b = rgb_a * 0.5 + 0.25 * (sample(uv + dir * -0.5) + sample(uv + dir * 0.5));

// Luma containment: prevent over-blurring
if (luma(rgb_b) < l_min) || (luma(rgb_b) > l_max) {
    return rgb_a;  // Use inner sample only
}
return rgb_b;
```

### Quality Levels

| Level | Edge Threshold | Span Max | Subpixel | Performance |
|-------|---------------|----------|----------|-------------|
| Low | 0.25 | 6 | 0.00 | Fastest |
| Medium | 0.166 | 8 | 0.50 | Balanced |
| High | 0.0833 | 10 | 0.75 | Quality |
| Ultra | 0.0625 | 12 | 1.00 | Best |

### Configuration

```rust
use vibe_renderer::{FxaaSettings, FxaaQuality};

let fxaa = FxaaSettings {
    enabled: true,
    quality: FxaaQuality::High,
    edge_threshold: 0.0833,      // Min edge contrast
    edge_threshold_min: 0.0312,  // Absolute minimum
    subpixel_quality: 0.75,      // Subpixel AA amount
};
```

### When to Use FXAA vs TAA

| Scenario | Recommendation |
|----------|----------------|
| Static scenes | TAA (better quality) |
| Fast motion / action games | FXAA (no ghosting) |
| Performance-critical | FXAA (cheaper) |
| Thin geometry / wires | TAA (temporal accumulation) |
| Both enabled | TAA first, FXAA as final cleanup |

## Exposure Control

Exposure multiplies HDR values before tone mapping:

```wgsl
fn apply_exposure(color: vec3<f32>, exposure: f32) -> vec3<f32> {
    return color * exposure;
}
```

### Auto-Exposure (Planned)

Future: Automatic exposure based on scene luminance histogram.

## Gamma Correction

Final step converts linear colors to sRGB for display:

```wgsl
fn gamma_correct(color: vec3<f32>, gamma: f32) -> vec3<f32> {
    return pow(color, vec3(1.0 / gamma));
}
```

Standard gamma is 2.2 for most displays.

## Full Pipeline Code

```wgsl
@fragment
fn postprocess_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample HDR scene
    var color = textureSample(hdr_texture, sampler, in.uv).rgb;

    // Apply SSAO
    let ao = textureSample(ssao_texture, sampler, in.uv).r;
    color *= ao;

    // Add bloom
    let bloom = textureSample(bloom_texture, sampler, in.uv).rgb;
    color += bloom * bloom_intensity;

    // Exposure
    color *= exposure;

    // Tone mapping
    color = aces_filmic(color);

    // Gamma correction
    color = pow(color, vec3(1.0 / gamma));

    return vec4(color, 1.0);
}
```

## Performance Tips

1. **Disable unused effects** - Each pass has overhead
2. **Lower SSAO samples** - Biggest performance impact
3. **Reduce bloom mips** - 3-4 usually sufficient
4. **Use FXAA Medium** - Best quality/performance ratio

## Quality Presets

| Preset | SSAO | Bloom | FXAA | Tone Mapping |
|--------|------|-------|------|--------------|
| Low | Off | 3 mips | Low | ACES |
| Medium | 16 samples | 4 mips | Medium | ACES |
| High | 32 samples | 5 mips | High | ACES |
| Ultra | 64 samples | 6 mips | High | ACES |
