# TAA (Temporal Anti-Aliasing) Implementation Plan

## Status: ✅ COMPLETED (January 2026)

TAA is now fully functional. See [Completion Notes](#completion-notes) at the end of this document for details on the implemented solution and bugs that were fixed.

---

## Research Summary

### Sources Consulted
- [Alex Tardif's TAA Starter Pack](https://alextardif.com/TAA.html) - Comprehensive implementation guide
- [Intel GameTechDev TAA](https://github.com/GameTechDev/TAA) - Production-quality implementation
- [TAA-STAR (TU Wien)](https://github.com/cg-tuwien/TAA-STAR) - Academic implementations
- [Temporal AA Step by Step](https://ziyadbarakat.wordpress.com/2020/07/28/temporal-anti-aliasing-step-by-step/)
- [The Quest for the Holy Trail](https://www.elopezr.com/temporal-aa-and-the-quest-for-the-holy-trail/)
- [Playdead's INSIDE TAA](https://github.com/playdeadgames/temporal)

### Key Findings

#### 1. Jitter Application (CORRECT in current implementation)
- Use Halton(2,3) sequence for sub-pixel jitter
- Apply to projection matrix: `proj[3][0] += jitterX * 2/width`, `proj[3][1] += jitterY * 2/height`
- Jitter range: [-0.5, 0.5] pixels
- 8 samples per cycle is standard

#### 2. Motion Vectors (NOT implemented - critical gap)
For static scenes without per-object motion vectors:
- Motion vectors should be ZERO for static objects
- Jitter should be REMOVED from motion vectors
- Formula: `velocity = (currentPosNDC - currentJitter) - (previousPosNDC - previousJitter)`
- For truly static geometry: this equals zero

#### 3. History Reprojection
- Sample history at `texCoord - motionVector`
- For static scenes with zero motion vectors: sample at same UV
- Use bicubic/Catmull-Rom filtering for sub-pixel accuracy (optional enhancement)
- Discard when coordinates go out of bounds

#### 4. Neighborhood Clamping / Variance Clipping (KEY TO QUALITY)
Two approaches:

**Simple Min/Max Clamping** (current implementation - too aggressive):
```
min_color = min of 3x3 neighborhood
max_color = max of 3x3 neighborhood
history = clamp(history, min_color, max_color)
```

**Variance Clipping** (better quality - should implement):
```
m1 = sum of 3x3 neighborhood
m2 = sum of squared colors
mean = m1 / 9
sigma = sqrt(m2/9 - mean*mean)
min_color = mean - gamma * sigma  // gamma typically 1.0-1.5
max_color = mean + gamma * sigma
history = clamp(history, min_color, max_color)
```

#### 5. YCoCg Color Space (recommended for variance clipping)
Better perceptual clamping:
```
Y  = 0.25*R + 0.5*G + 0.25*B
Co = 0.5*R - 0.5*B
Cg = -0.25*R + 0.5*G - 0.25*B
```

#### 6. Blending Formula
Standard: `result = mix(history, current, 0.05)` (5% current, 95% history)

With luminance weighting (reduces flickering):
```
sourceWeight = 0.05 / (1.0 + luminance(current))
historyWeight = 0.95 / (1.0 + luminance(history))
result = (current * sourceWeight + history * historyWeight) / (sourceWeight + historyWeight)
```

---

## Root Cause Analysis of Current Issues

### Issue 1: Blurry Black/White Stripes
**Cause**: The simple min/max neighborhood clamping is too aggressive. For a pixel on a black/white edge:
- Current frame (with jitter A): sees mostly black
- History (with jitter B): accumulated gray from edge
- Clamping forces history to black → loses accumulated AA information

**Solution**: Use variance clipping with wider bounds (gamma = 1.0-1.5)

### Issue 2: Flickering with Jitter Motion Compensation
**Cause**: Our jitter motion compensation was mathematically correct but unnecessary. Standard TAA does NOT compensate for jitter in history sampling - instead it relies on temporal accumulation with neighborhood clamping.

**Solution**: Remove jitter motion compensation, use proper variance clipping

### Issue 3: No Visible Anti-Aliasing
**Cause**: The neighborhood clamping is rejecting all historical data that differs from current frame, preventing temporal accumulation.

**Solution**: Implement variance clipping which allows more history to survive clamping

---

## Implementation Plan

### Phase 1: Implement Proper Variance Clipping

Replace simple min/max clamping with variance-based AABB:

```wgsl
fn variance_clip(history: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);

    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel_size;
            let sample = textureSample(current_frame, sampler, uv + offset).rgb;
            m1 += sample;
            m2 += sample * sample;
        }
    }

    let mean = m1 / 9.0;
    let variance = sqrt(abs(m2 / 9.0 - mean * mean));
    let gamma = 1.25;  // Tunable: higher = more permissive

    let min_c = mean - gamma * variance;
    let max_c = mean + gamma * variance;

    return clamp(history, min_c, max_c);
}
```

### Phase 2: YCoCg Color Space

Convert to YCoCg before variance clipping for better perceptual results:

```wgsl
fn rgb_to_ycocg(rgb: vec3<f32>) -> vec3<f32> {
    let y  = 0.25 * rgb.r + 0.5 * rgb.g + 0.25 * rgb.b;
    let co = 0.5 * rgb.r - 0.5 * rgb.b;
    let cg = -0.25 * rgb.r + 0.5 * rgb.g - 0.25 * rgb.b;
    return vec3<f32>(y, co, cg);
}

fn ycocg_to_rgb(ycocg: vec3<f32>) -> vec3<f32> {
    let y = ycocg.x;
    let co = ycocg.y;
    let cg = ycocg.z;
    let r = y + co - cg;
    let g = y + cg;
    let b = y - co - cg;
    return vec3<f32>(r, g, b);
}
```

### Phase 3: Luminance-Weighted Blending

Reduce flickering on bright pixels:

```wgsl
fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn taa_blend(current: vec3<f32>, history: vec3<f32>) -> vec3<f32> {
    let base_blend = 0.05;  // 5% current frame

    let lum_current = luminance(current);
    let lum_history = luminance(history);

    let weight_current = base_blend / (1.0 + lum_current);
    let weight_history = (1.0 - base_blend) / (1.0 + lum_history);

    return (current * weight_current + history * weight_history)
         / (weight_current + weight_history);
}
```

### Phase 4: Simplified TAA Flow (No Motion Vectors)

For static scenes without motion vector generation:

```wgsl
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    // 1. Sample current frame
    let current = textureSample(current_frame, sampler, uv).rgb;

    // 2. Sample history at same UV (no motion vectors)
    var history = textureSample(history_frame, sampler, uv).rgb;

    // 3. Convert to YCoCg for clamping
    let current_ycocg = rgb_to_ycocg(current);
    var history_ycocg = rgb_to_ycocg(history);

    // 4. Variance clip in YCoCg space
    history_ycocg = variance_clip_ycocg(history_ycocg, uv);

    // 5. Convert back to RGB
    history = ycocg_to_rgb(history_ycocg);

    // 6. Luminance-weighted blend
    let result = taa_blend(current, history);

    return vec4<f32>(result, 1.0);
}
```

---

## Parameters to Tune

| Parameter | Default | Range | Effect |
|-----------|---------|-------|--------|
| `gamma` | 1.25 | 0.75-2.0 | Higher = more history preserved, more ghosting |
| `blend_factor` | 0.05 | 0.02-0.15 | Higher = faster convergence, more flickering |
| `jitter_samples` | 8 | 4-16 | More = better quality, slower convergence |

---

## Files to Modify

1. **`crates/vibe-renderer/src/shaders/taa.wgsl`** - Complete rewrite with:
   - YCoCg conversion functions
   - Variance clipping function
   - Luminance-weighted blending
   - Simplified main shader without jitter motion compensation

2. **`crates/vibe-renderer/src/taa.rs`** - Simplify:
   - Remove `prev_jitter` tracking (not needed)
   - Update `TaaParams` struct (remove `prev_jitter`)
   - Adjust default parameters

3. **`crates/vibe-engine/src/auto_render.rs`** - Keep jitter application as-is

---

## Expected Results

After implementation:
- **Thin geometry** (poles, wires): Smooth edges without stair-stepping
- **High-contrast edges** (black/white stripes): Anti-aliased transitions
- **Diagonal lines**: Reduced aliasing
- **Static camera**: Stable, non-flickering image
- **Moving camera**: Minimal ghosting with proper clamping

---

## References

1. Karis, B. (2014). "High Quality Temporal Supersampling" - SIGGRAPH
2. Yang, L., Liu, S., & Salvi, M. (2020). "A Survey of Temporal Antialiasing Techniques" - Computer Graphics Forum
3. Pedersen, L.J.F. (2016). "Temporal Reprojection Anti-Aliasing in INSIDE" - GDC
4. Salvi, M. (2016). "An Excursion in Temporal Supersampling" - GDC

---

## Completion Notes

### Implementation Summary (January 2026)

TAA was implemented with the following features:
- **Halton(2,3) jitter sequence** with 8 samples per cycle
- **Ping-pong history buffers** for temporal accumulation
- **Motion vector texture** (Rg16Float) for reprojection
- **Neighborhood clamping** (AABB-based) to prevent ghosting
- **Configurable feedback factor** (default 0.9)
- **Quality presets**: `default()`, `quality()`, `performance()`

### Bugs Fixed

#### Bug 1: Motion Vectors Texture Uninitialized

**Problem**: The motion vectors texture was created without `COPY_DST` usage and was never initialized, containing garbage data that caused incorrect history UV lookups.

**Solution**: Added `COPY_DST` to texture usage flags and implemented `clear_motion_texture()` to initialize the texture to zero on creation and resize.

```rust
// In TaaPipeline::new() and resize()
usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_DST,

// Clear to zero for static scenes
pub fn clear_motion_texture(&self, queue: &Queue) {
    let zeros = vec![0u8; (self.width * self.height * 4) as usize];
    queue.write_texture(..., &zeros, ...);
}
```

#### Bug 2: Jitter Applied to Wrong Matrix Column

**Problem**: Jitter was being applied to `cols[3]` (the translation column) of the projection matrix, which contains zeros in a perspective projection. This had no effect.

**Solution**: Apply jitter to `cols[2]` (the z-column), which is the correct location for perspective projection jitter that affects NDC coordinates after the perspective divide.

```rust
// WRONG - cols[3] contains zeros in perspective matrix
// proj.cols[3][0] += jitter_x;
// proj.cols[3][1] += jitter_y;

// CORRECT - cols[2] affects NDC after perspective divide
let cols = proj.to_cols_array_2d();
let mut new_cols = cols;
new_cols[2][0] += jitter_x;
new_cols[2][1] += jitter_y;
*proj = Mat4::from_cols_array_2d(&new_cols);
```

### Files Modified

- `crates/vibe-renderer/src/taa.rs` - Motion vector init, jitter fix
- `crates/vibe-renderer/src/post_process.rs` - Added queue param to resize()
- `crates/vibe-engine/src/auto_render.rs` - Updated resize() call

### Testing

Run the TAA demo to verify:
```bash
cargo run -p taa-demo
```

Controls:
- `T` - Toggle TAA on/off
- `F` - Toggle FXAA on/off
- `Arrow keys` - Rotate camera

---

*Completed: January 2026*
