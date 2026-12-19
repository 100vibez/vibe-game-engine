# SSR Implementation Analysis Report

> **Historical record.** This analysis concerns a fixed defect in the January 2026 demo. The renderer has since replaced that SSR code.
> See [how screen-space reflections work today](../../../../docs/rendering/post-processing.md#ssr). [January 2026 collection](../README.md)

## Issue Description

The SSR (Screen-Space Reflections) implementation exhibits a visual artifact where reflections appear as **horizontal stretched/smeared lines** instead of proper reflections. The reflections on the floor show fragmented horizontal streaks with no coherent reflection of the scene objects above.

> Archive note: the original “Screenshot showing horizontal stretching artifact” at `../examples/ssr-demo/screenshots/ssr-artifact.png` is missing from the archive.

---

## Executive Summary

After comprehensive analysis of the SSR implementation, I've **confirmed the root cause**:

### Root Cause: Depth Convention Mismatch

| Priority | Issue | File | Status |
|----------|-------|------|--------|
| **CRITICAL** | Depth conversion assumes OpenGL `[-1,1]` but projection uses WebGPU `[0,1]` | `ssr_raymarch.wgsl:75` | **CONFIRMED** |

The projection matrix (`Mat4::perspective_rh` in `camera.rs:193`) produces depth in range `[0,1]`, but the SSR shader incorrectly converts depth to `[-1,1]` range before reconstruction.

**The Fix**: Remove the depth range conversion at line 75:
```wgsl
// Change from:
let ndc_z = depth * 2.0 - 1.0;
// To:
let ndc_z = depth;
```

### Additional Issues Found (Lower Priority)

| Priority | Issue | File | Impact |
|----------|-------|------|--------|
| **MEDIUM** | Ray marching step size calculation suboptimal for grazing angles | `ssr_raymarch.wgsl:151-152` | Can cause rays to skip geometry |
| **LOW** | Half-resolution resolve params use full-res dimensions | `ssr_pass.rs:360-361` | Minor blur kernel inaccuracy |

---

## 1. Architecture Overview

### 1.1 SSR Pipeline Flow

```
                    ┌─────────────────┐
                    │  GBuffer Pass   │
                    │ (normals, depth)│
                    └────────┬────────┘
                             │
                             ▼
                    ┌─────────────────┐
                    │   HiZ Pyramid   │
                    │   Generation    │
                    └────────┬────────┘
                             │
                             ▼
┌─────────────────────────────────────────────────────┐
│              SSR Ray March (Compute)                │
│  - Reconstruct view-space position from depth       │
│  - Calculate reflection direction from normal       │
│  - March ray using HiZ traversal                    │
│  - Output hit UV + confidence mask                  │
└────────────────────────┬────────────────────────────┘
                         │
                         ▼
┌─────────────────────────────────────────────────────┐
│              SSR Resolve (Render)                   │
│  - Sample scene color at hit UV                     │
│  - Blend with IBL fallback                          │
│  - Apply roughness-based blur                       │
└─────────────────────────────────────────────────────┘
```

### 1.2 Key Files

| Component | File Path |
|-----------|-----------|
| Ray March Shader | `crates/vibe-renderer/src/shaders/ssr_raymarch.wgsl` |
| Resolve Shader | `crates/vibe-renderer/src/shaders/ssr_resolve.wgsl` |
| HiZ Copy Shader | `crates/vibe-renderer/src/shaders/hiz_copy_depth.wgsl` |
| GBuffer Shader | `crates/vibe-renderer/src/shaders/gbuffer.wgsl` |
| SSR Pipeline | `crates/vibe-renderer/src/ssr/pipeline.rs` |
| SSR Pass | `crates/vibe-renderer/src/pass/ssr_pass.rs` |
| Settings | `crates/vibe-renderer/src/ssr/settings.rs` |
| Uniforms | `crates/vibe-renderer/src/ssr/uniforms.rs` |

---

## 2. Detailed Analysis

### 2.1 Issue #1: Depth Comparison Mismatch (HIGH PRIORITY)

**Location**: `ssr_raymarch.wgsl:182-188`

**The Problem**:
The ray marching loop samples depth from the HiZ pyramid and reconstructs a view-space position, but the depth comparison logic mixes different depth representations:

```wgsl
// Line 182: Sample HiZ depth (0-1 range, non-linear)
let sampled_depth = sample_hiz(current_uv, 0.0);

// Line 183-184: Reconstruct to view space and extract Z
let sampled_view_pos = reconstruct_view_position(current_uv, sampled_depth);
let sampled_view_depth = -sampled_view_pos.z;  // Linear view-space Z
let ray_view_depth = -current_view_pos.z;       // Linear view-space Z

// Line 188: Compare depths
let depth_diff = ray_view_depth - sampled_view_depth;
```

**Why This Is Suspicious**:
1. The `reconstruct_view_position` function (lines 68-83) converts from NDC depth range `[-1, 1]` using the inverse projection matrix
2. However, WebGPU uses depth range `[0, 1]`, not `[-1, 1]`
3. Line 75 does `let ndc_z = depth * 2.0 - 1.0` which assumes OpenGL-style depth, but WebGPU/Vulkan use different conventions

**The Fix**:
Verify the depth buffer format and projection matrix conventions. If using standard WebGPU depth `[0, 1]`:

```wgsl
// Option A: Use depth directly without NDC conversion
fn reconstruct_view_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc_x = uv.x * 2.0 - 1.0;
    let ndc_y = (1.0 - uv.y) * 2.0 - 1.0;
    // For WebGPU, depth is already in [0,1] and projection expects this
    let clip_pos = vec4<f32>(ndc_x, ndc_y, depth, 1.0);
    let view_pos = camera.inv_projection * clip_pos;
    return view_pos.xyz / view_pos.w;
}
```

Or ensure the projection matrix is configured for the correct depth range.

---

### 2.2 Issue #2: HiZ Pyramid Depth Format (HIGH PRIORITY)

**Location**: `hiz_copy_depth.wgsl:36-37`

**The Problem**:
The HiZ copy shader loads depth as a scalar but outputs it in an RGBA format:

```wgsl
let depth = textureLoad(depth_texture, coord, 0);
return vec4<f32>(depth, 0.0, 0.0, 1.0);
```

**Concerns**:
1. The HiZ pyramid texture format must be `R32Float` to preserve full depth precision
2. If the pipeline creates it as `Rgba16Float` (seen in `pipeline.rs:51`), there's a format mismatch
3. The HiZ sampler in `ssr_raymarch.wgsl:115-117` samples `.r` channel, which should work, but precision loss could cause artifacts

**Verification Needed**:
Check `depth_prepass/hiz.rs` to confirm the HiZ texture format matches expectations.

---

### 2.3 Issue #3: Ray Marching Step Size (MEDIUM PRIORITY)

**Location**: `ssr_raymarch.wgsl:151-153`

**The Problem**:
```wgsl
let angle_scale = max(0.1, abs(ray_dir.z));
let step_length = (params.max_distance / f32(params.max_steps)) * angle_scale;
```

**Issues**:
1. `angle_scale` uses only the Z component of the ray direction
2. For grazing-angle reflections (common on floors), `ray_dir.z` can be very small
3. The `max(0.1, ...)` clamp prevents extremely small steps but may still be insufficient
4. Grazing rays need **more** steps (smaller step size), but this formula gives them **fewer**

**Expected Behavior**:
For rays nearly parallel to the screen (small `ray_dir.z`), we need more steps to accurately trace the reflection.

**Suggested Fix**:
```wgsl
// Inverse relationship - grazing rays need smaller steps
let angle_scale = 1.0 / max(0.1, abs(ray_dir.z));
let step_length = (params.max_distance / f32(params.max_steps)) / angle_scale;
```

Or use screen-space ray marching for better accuracy with grazing rays.

---

### 2.4 Issue #4: Potential Y-Coordinate UV Issue (MEDIUM PRIORITY)

**Location**: Multiple files

**Observation**:
The horizontal stretching pattern suggests the Y-coordinate of hit UVs may be incorrect or collapsed.

**UV Convention Analysis**:

| Shader | UV Origin | Y Direction |
|--------|-----------|-------------|
| `blit.wgsl` | Top-left | Down (correct) |
| `hiz_copy_depth.wgsl` | Top-left | Down (correct) |
| `ssr_resolve.wgsl` | Top-left | Down (correct) |
| `ssr_raymarch.wgsl` reconstruct | Top-left | Down (correct) |
| `ssr_raymarch.wgsl` project | Top-left | Down (correct) |

The UV conventions appear consistent. However, verify that:
1. The GBuffer textures use the same UV space
2. The scene color copy uses the same UV space
3. No intermediate transforms flip Y

---

### 2.5 Issue #5: Half-Resolution Mismatch (LOW-MEDIUM PRIORITY)

**Location**: `ssr_pass.rs:360-361`

**The Problem**:
When half-resolution SSR is enabled:
- Output texture size: 960x540
- Resolve params use full resolution: 1920x1080

```rust
let resolve_params =
    SsrResolveParams::new(self.width, self.height, true, self.settings.debug_mode);
```

**Impact**:
The `inv_screen_size` in resolve params will be based on full resolution, but the blur kernel in `ssr_resolve.wgsl:78` uses these values:

```wgsl
let blur_radius = roughness * 2.0 * params.inv_screen_size;
```

This might cause incorrect blur sampling, though it shouldn't cause the horizontal stretching.

---

## 3. Coordinate Space Reference

### 3.1 Space Definitions

| Space | X Range | Y Range | Z Range | Notes |
|-------|---------|---------|---------|-------|
| UV/Screen | [0, 1] | [0, 1] | N/A | (0,0) = top-left |
| NDC (WebGPU) | [-1, 1] | [-1, 1] | [0, 1] | Y-up, Z-forward |
| View | unbounded | unbounded | negative | Camera at origin, looking -Z |
| Clip | [-w, w] | [-w, w] | [0, w] | Before perspective divide |

### 3.2 Transform Chain

```
World Space
    │
    ▼ (view matrix)
View Space
    │
    ▼ (projection matrix)
Clip Space
    │
    ▼ (perspective divide: xyz/w)
NDC Space
    │
    ▼ (UV conversion with Y-flip)
Screen/UV Space
```

### 3.3 Critical Transforms in Code

**UV → NDC** (`ssr_raymarch.wgsl:72-75`):
```wgsl
let ndc_x = uv.x * 2.0 - 1.0;           // [0,1] → [-1,1]
let ndc_y = (1.0 - uv.y) * 2.0 - 1.0;   // [0,1] Y-down → [-1,1] Y-up
let ndc_z = depth * 2.0 - 1.0;          // [0,1] → [-1,1] ← POTENTIAL ISSUE
```

**NDC → UV** (`ssr_raymarch.wgsl:94-96`):
```wgsl
let uv = vec2<f32>(
    (ndc.x + 1.0) * 0.5,                // [-1,1] → [0,1]
    (1.0 - ndc.y) * 0.5                 // [-1,1] Y-up → [0,1] Y-down
);
```

---

## 4. Recommended Fixes

### 4.1 Immediate Actions (Fix the Bug)

1. **Verify Depth Convention**
   - Check if projection matrix uses `[0,1]` or `[-1,1]` depth range
   - Update `reconstruct_view_position` accordingly
   - File: `ssr_raymarch.wgsl:68-83`

2. **Add Debug Visualization**
   - Output raw view-space normals as color
   - Output ray direction as color
   - Output hit UV directly to verify coordinates
   - Use the existing debug mode infrastructure (`debug_mode` parameter)

3. **Test Full-Resolution SSR**
   - Temporarily disable half-resolution to isolate issues
   - If artifact disappears, focus on half-res handling

### 4.2 Shader Fixes

**Fix 1: Depth Reconstruction (if using Vulkan/WebGPU conventions)**

```wgsl
fn reconstruct_view_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc_x = uv.x * 2.0 - 1.0;
    let ndc_y = (1.0 - uv.y) * 2.0 - 1.0;
    // WebGPU depth is [0,1], projection matrix should match
    let clip_pos = vec4<f32>(ndc_x, ndc_y, depth, 1.0);
    let view_pos = camera.inv_projection * clip_pos;
    return view_pos.xyz / view_pos.w;
}
```

**Fix 2: Ray Step Size for Grazing Angles**

```wgsl
// Better step size calculation for grazing rays
let screen_ray_length = length((project_to_screen(ray_origin + ray_dir) -
                                project_to_screen(ray_origin)).xy);
let adaptive_steps = max(params.max_steps, u32(screen_ray_length * f32(params.max_steps)));
let step_length = params.max_distance / f32(adaptive_steps);
```

### 4.3 Code Review Checklist

- [ ] Verify projection matrix depth range configuration
- [ ] Confirm HiZ pyramid texture format is `R32Float`
- [ ] Check GBuffer normal storage (should be view-space, range [-1,1])
- [ ] Validate UV space consistency across all shaders
- [ ] Test with `half_resolution = false`
- [ ] Add comprehensive debug visualization modes

---

## 5. Testing Recommendations

### 5.1 Debug Mode Enhancements

Add these debug visualization modes to `ssr_raymarch.wgsl`:

```wgsl
// Debug mode 4: Output view-space normal
if params.debug_mode == 4u {
    textureStore(output_hit_uv, pixel, vec4<f32>(normal * 0.5 + 0.5, 1.0));
    return;
}

// Debug mode 5: Output reflection direction
if params.debug_mode == 5u {
    textureStore(output_hit_uv, pixel, vec4<f32>(reflect_dir * 0.5 + 0.5, 1.0));
    return;
}

// Debug mode 6: Output reconstructed view position (normalized)
if params.debug_mode == 6u {
    let pos_normalized = view_pos / params.max_distance;
    textureStore(output_hit_uv, pixel, vec4<f32>(pos_normalized, 1.0));
    return;
}
```

### 5.2 Test Cases

1. **Simple Scene**: Single reflective plane with single object above it
2. **Camera Angles**: Test from various angles (top-down, grazing, side)
3. **Resolution Modes**: Compare half-res vs full-res output
4. **Quality Presets**: Test all quality presets (low, medium, high, ultra)

---

## 6. Root Cause: CONFIRMED

### Depth Convention Mismatch

**The root cause has been confirmed.** The projection matrix uses WebGPU/Vulkan depth range `[0,1]`, but the SSR shader incorrectly converts depth to OpenGL range `[-1,1]`.

**Evidence from `camera.rs:193`:**
```rust
Mat4::perspective_rh(fov, aspect, near, far)
```

Glam's `perspective_rh` produces a projection matrix with **depth range `[0, 1]`** (WebGPU/Vulkan convention).

**Bug in `ssr_raymarch.wgsl:75`:**
```wgsl
let ndc_z = depth * 2.0 - 1.0;  // WRONG: Converts [0,1] to [-1,1]
```

This incorrect conversion causes:
1. View-space Z positions are reconstructed incorrectly
2. Depth comparisons during ray marching fail
3. Rays hit at wrong screen positions
4. The horizontal stretching pattern emerges because Y-coordinate is more sensitive to depth errors in the projection math

---

## 7. The Fix

### Primary Fix (Required)

In `ssr_raymarch.wgsl`, change the `reconstruct_view_position` function:

```wgsl
fn reconstruct_view_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    // Convert UV [0,1] to NDC [-1,1]
    let ndc_x = uv.x * 2.0 - 1.0;
    let ndc_y = (1.0 - uv.y) * 2.0 - 1.0;

    // FIXED: Use depth directly - projection matrix uses [0,1] range
    let ndc_z = depth;  // Was: depth * 2.0 - 1.0

    let clip_pos = vec4<f32>(ndc_x, ndc_y, ndc_z, 1.0);
    let view_pos = camera.inv_projection * clip_pos;
    return view_pos.xyz / view_pos.w;
}
```

### Secondary Fix (Consistency)

Also update `project_to_screen` at line 100:

```wgsl
// FIXED: Don't convert depth back to [0,1] since projection already outputs [0,1]
let depth01 = ndc.z;  // Was: ndc.z * 0.5 + 0.5
```

### Verification

After applying the fix, the SSR should produce proper reflections without horizontal stretching.

---

## Appendix A: File Line References

| Description | File | Lines |
|-------------|------|-------|
| View position reconstruction | `ssr_raymarch.wgsl` | 68-83 |
| Screen projection | `ssr_raymarch.wgsl` | 86-102 |
| Ray marching loop | `ssr_raymarch.wgsl` | 161-236 |
| Reflection direction | `ssr_raymarch.wgsl` | 299-311 |
| HiZ sampling | `ssr_raymarch.wgsl` | 115-117, 182 |
| Hit UV output | `ssr_raymarch.wgsl` | 317 |
| Resolve sampling | `ssr_resolve.wgsl` | 115-142 |
| HiZ copy depth | `hiz_copy_depth.wgsl` | 29-38 |
| GBuffer normal output | `gbuffer.wgsl` | 52-57, 67-71 |
| SSR params creation | `ssr_pass.rs` | 360-361 |
| Output texture size | `pipeline.rs` | 37-39 |

---

*Report generated: 2026-01-15*
*Analyzer: Claude Code*
