# Post-Processing Integration

> **Historical record.** The demo issue and integration steps refer to an earlier rendering pipeline.
> See [Post-Processing](../../docs/rendering/post-processing.md) for the effects and settings available today. [Archive index](README.md)

**Status:** ✅ Complete

**Issue:** Post-processing infrastructure exists (HDR, Bloom, Tonemapping) but is not integrated into the rendering pipeline. The `post-processing-demo` renders without any post-processing effects.

---

## Problem Analysis

### Current Rendering Flow

```
Shadow Pass → Shadow Map (depth only)
     ↓
Skybox Pass → Swapchain (LDR)
     ↓
PBR Pass → Swapchain (LDR)
     ↓
Present
```

**Problems:**
1. Rendering directly to swapchain (Bgra8UnormSrgb - LDR format)
2. Emissive values > 1.0 are clamped - no HDR
3. No bloom extraction or processing
4. No proper tonemapping (HDR → LDR conversion)

### Existing Infrastructure (Not Connected)

| Component | File | Status |
|-----------|------|--------|
| `HdrRenderTarget` | `hdr_target.rs` | Ready - Rgba16Float render target |
| `BloomPipeline` | `bloom.rs` | Ready - downsample/upsample with threshold |
| `ToneMappingPipeline` | `tonemapping.rs` | Ready - ACES, Reinhard, etc. |
| `PostProcessPipeline` | `post_process.rs` | Ready - combines HDR + tonemapping |

---

## Goal

Enable HDR rendering with bloom and tonemapping:

```
Shadow Pass → Shadow Map
     ↓
Skybox Pass → HDR Target (Rgba16Float)
     ↓
PBR Pass → HDR Target
     ↓
Bloom Pass → Bloom texture (threshold + blur)
     ↓
Composite + Tonemap → Swapchain (LDR)
     ↓
Present
```

**Expected Results:**
- Emissive surfaces create visible bloom halos
- HDR values properly tone-mapped to display range
- post-processing-demo shows glowing emissive spheres

---

## Implementation Plan

### Step 1: Add Post-Processing Resources to AutoRenderState

**File:** `crates/vibe-engine/src/auto_render.rs`

Add new fields:
```rust
// Post-processing
pub post_process: PostProcessPipeline,
pub bloom: BloomPipeline,
```

In `AutoRenderState::new()`:
```rust
// Create post-processing pipeline
let post_process = PostProcessPipeline::new(
    &context.device,
    &context.queue,
    context.surface_config.width,
    context.surface_config.height,
    context.surface_format(),
);

// Create bloom pipeline
let bloom_settings = BloomSettings {
    threshold: 1.0,    // Only bloom pixels > 1.0 brightness
    intensity: 1.0,
    knee: 0.1,
    mip_levels: 5,
};
let bloom = BloomPipeline::new(
    &context.device,
    context.surface_config.width,
    context.surface_config.height,
    &bloom_settings,
);
```

### Step 2: Update Resize Handling

**File:** `crates/vibe-engine/src/auto_render.rs`

In `AutoRenderState::resize()`:
```rust
pub fn resize(&mut self, width: u32, height: u32) {
    self.depth_texture = create_depth_texture(&self.context.device, width, height);
    self.post_process.resize(&self.context.device, width, height);
    self.bloom.resize(&self.context.device, width, height);
}
```

### Step 3: Update PBR Pipeline for HDR Output

**File:** `crates/vibe-renderer/src/pbr_pipeline.rs`

The PBR pipeline currently outputs to sRGB format. We need a variant that outputs to HDR (Rgba16Float).

Option A: Make PbrPipeline configurable for output format
Option B: Create the pipeline with HDR format from the start

**Chosen: Option A** - Add a method to recreate pipeline for HDR:
```rust
impl PbrPipeline {
    pub fn new_for_hdr(device: &Device, depth_format: Option<TextureFormat>) -> Self {
        Self::new(device, wgpu::TextureFormat::Rgba16Float, depth_format)
    }
}
```

### Step 4: Modify Rendering Flow

**File:** `crates/vibe-engine/src/auto_render.rs`

Current flow in `render_frame()`:
```rust
// Renders to: view (swapchain)
```

New flow:
```rust
// 1. Get HDR target from post_process
let hdr_view = render_state.post_process.hdr_target().view();
let hdr_depth = render_state.post_process.hdr_target().depth_view();

// 2. Shadow pass (unchanged - renders to shadow map)

// 3. Skybox pass → HDR target
render_pass.color_attachments = [hdr_view];
render_pass.depth_attachment = hdr_depth;

// 4. PBR pass → HDR target
render_pass.color_attachments = [hdr_view];
render_pass.depth_attachment = hdr_depth;

// 5. Bloom pass
let bloom_result = render_state.bloom.render(
    &device,
    &mut encoder,
    &queue,
    hdr_view,
);

// 6. Composite: HDR + bloom → swapchain with tonemapping
render_state.post_process.apply(&mut encoder, &swapchain_view);
```

### Step 5: Update Skybox Pipeline for HDR

The skybox pipeline also needs to output to HDR format.

**File:** `crates/vibe-renderer/src/skybox.rs`

Add HDR variant:
```rust
impl SkyboxPipeline {
    pub fn new_for_hdr(device: &Device, depth_format: Option<TextureFormat>) -> Self {
        Self::new(device, wgpu::TextureFormat::Rgba16Float, depth_format)
    }
}
```

### Step 6: Add Bloom Composite Shader

The current `PostProcessPipeline` only does tonemapping. We need to add bloom to the composite.

**Option A:** Modify tonemapping shader to accept bloom texture
**Option B:** Add a separate bloom composite pass before tonemapping

**Chosen: Option A** - Simpler, single pass

Update `tonemapping.wgsl`:
```wgsl
@group(0) @binding(0) var hdr_texture: texture_2d<f32>;
@group(0) @binding(1) var bloom_texture: texture_2d<f32>;  // NEW
@group(0) @binding(2) var tex_sampler: sampler;
@group(0) @binding(3) var<uniform> params: ToneMappingParams;

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let hdr_color = textureSample(hdr_texture, tex_sampler, uv).rgb;
    let bloom_color = textureSample(bloom_texture, tex_sampler, uv).rgb;

    // Add bloom
    let combined = hdr_color + bloom_color * params.bloom_intensity;

    // Apply tonemapping
    let ldr = tonemap(combined, params.exposure);

    // Gamma correction
    return vec4(pow(ldr, vec3(1.0 / params.gamma)), 1.0);
}
```

---

## Files to Modify

| File | Changes |
|------|---------|
| `crates/vibe-engine/src/auto_render.rs` | Add post-processing resources, modify render flow |
| `crates/vibe-renderer/src/pbr_pipeline.rs` | Add HDR output format support |
| `crates/vibe-renderer/src/skybox.rs` | Add HDR output format support |
| `crates/vibe-renderer/src/post_process.rs` | Add bloom integration |
| `crates/vibe-renderer/src/tonemapping.rs` | Add bloom texture input |
| `crates/vibe-renderer/src/shaders/tonemapping.wgsl` | Add bloom composite |

---

## Implementation Order

1. **Update PbrPipeline** - Add `new_for_hdr()` constructor
2. **Update SkyboxPipeline** - Add `new_for_hdr()` constructor
3. **Update ToneMappingPipeline** - Add bloom texture binding
4. **Update tonemapping.wgsl** - Add bloom composite
5. **Update PostProcessPipeline** - Integrate bloom rendering
6. **Update AutoRenderState** - Add post-processing resources
7. **Update render_frame()** - New rendering flow
8. **Test with post-processing-demo**

---

## Expected Result

- `post-processing-demo` shows emissive spheres with visible bloom halos
- HDR values properly preserved and tone-mapped
- Bright areas bleed light into surrounding pixels
- All existing demos continue to work (with improved visuals)

---

## Technical Notes

### HDR Format
Using `Rgba16Float` for HDR target:
- 16-bit float per channel
- Range: ~-65504 to +65504
- Sufficient for HDR content

### Bloom Algorithm
Using CoD:AW style progressive downsample/upsample:
- 5 mip levels (1/2, 1/4, 1/8, 1/16, 1/32 resolution)
- 13-tap Karis average on first downsample
- 9-tap tent filter on upsample
- Additive blending during upsample

### Tonemapping
Default to ACES filmic tonemapping:
- Good highlight rolloff
- Preserves color saturation
- Industry standard

---

## Implementation Summary

**Completed January 2026**

### Changes Made

1. **PBR Shader** (`pbr_forward.wgsl`): Removed inline tonemapping and gamma correction - now outputs raw linear HDR values

2. **Tonemapping Shader** (`tonemapping.wgsl`): Removed manual gamma correction since sRGB output format handles it automatically; added bloom texture binding

3. **ToneMappingPipeline** (`tonemapping.rs`): Added bloom_intensity to uniform struct; added bloom texture binding to bind group

4. **PostProcessPipeline** (`post_process.rs`):
   - Integrated BloomPipeline
   - Integrated FxaaPipeline with intermediate LDR texture
   - Added `fxaa_enabled` and `fxaa_quality` settings
   - Updated apply() flow: Bloom → Tonemap → FXAA → Output
   - Reduced default bloom_intensity to 0.3

5. **AutoRenderState** (`auto_render.rs`): Added PostProcessPipeline; changed PBR and Skybox pipelines to use Rgba16Float HDR format; updated render_frame() to render to HDR target then apply post-processing

### Key Fixes

- **Double gamma correction**: Removed gamma from PBR shader (was applied there AND by sRGB swapchain)
- **Double tonemapping**: Removed Reinhard from PBR shader (post-process handles ACES)
- **Bloom intensity**: Reduced from 1.0 to 0.3 for subtler effect

### Post-Processing Effects Status

| Effect | Status | Notes |
|--------|--------|-------|
| HDR Rendering | ✅ Complete | Rgba16Float target |
| Bloom | ✅ Complete | Multi-pass downsample/upsample |
| Tonemapping | ✅ Complete | ACES, Reinhard, Uncharted2, Linear |
| FXAA | ✅ Complete | Low/Medium/High/Ultra quality presets |
| SSAO | ❌ Not integrated | Requires G-buffer normals |

### SSAO Implementation Notes

SSAO is implemented in `ssao.rs` but NOT integrated because it requires world-space normals as input. Options for future implementation:
1. Add Multi-Render Target (MRT) to PBR pass to output normals alongside color
2. Reconstruct normals from depth buffer (less accurate but simpler)
3. Full deferred rendering pipeline

---

*Created: January 2026*
