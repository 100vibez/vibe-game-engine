# IBL GPU Migration - COMPLETED

> **Historical record.** The timings compare the two implementations tested in January 2026.
> See [how the GPU lights the scene from the sky today](../../docs/rendering/ibl.md). [Archive index](README.md)

**Completion Date:** January 2, 2026

## Summary

Migrated all IBL (Image-Based Lighting) texture generation from CPU to GPU compute shaders, reducing startup time from **38+ seconds to <1 second** (97%+ improvement).

---

## Problem

The original IBL implementation performed all precomputation on the CPU:

| Component | Operations | Time |
|-----------|------------|------|
| BRDF LUT | 256×256×128 samples = ~8M | ~10s |
| Irradiance Map | 32×32×6×64 samples = ~400K | ~8s |
| Prefilter Map | 128×128×5×6×64 samples = ~31M | ~20s |
| **Total** | **~40M operations** | **38+ seconds** |

This was unacceptable for a real-time game engine.

---

## Solution

All IBL texture generation now runs on **GPU compute shaders** with significantly higher sample counts:

| Component | GPU Samples | Quality Improvement |
|-----------|-------------|---------------------|
| BRDF LUT | 1024/pixel | 8× more samples |
| Irradiance Map | 256/pixel | 4× more samples |
| Prefilter Map | 256-512/pixel | 4-8× more samples |

---

## Implementation Details

### Buffer-Based Compute Approach

WebGPU storage textures are not filterable. The solution uses a buffer-based approach:

```
┌─────────────────────────────────────────────────────────────────┐
│           GPU Compute → Buffer → Texture Pipeline               │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  ┌──────────────┐    ┌──────────────┐    ┌──────────────┐      │
│  │   Compute    │    │   Storage    │    │   Staging    │      │
│  │   Shader     │───▶│   Buffer     │───▶│   Buffer     │      │
│  │   (WGSL)     │    │  (vec4<f32>) │    │  (MAP_READ)  │      │
│  └──────────────┘    └──────────────┘    └──────────────┘      │
│                                                 │               │
│                                                 ▼               │
│                                          ┌──────────────┐      │
│                                          │  f32 → f16   │      │
│                                          │  Conversion  │      │
│                                          └──────────────┘      │
│                                                 │               │
│                                                 ▼               │
│                                          ┌──────────────┐      │
│                                          │    Final     │      │
│                                          │   Texture    │      │
│                                          │ (RGBA16Float)│      │
│                                          └──────────────┘      │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

### BRDF LUT Compute Shader

```wgsl
@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let NdotV = (f32(id.x) + 0.5) / f32(SIZE);
    let roughness = (f32(id.y) + 0.5) / f32(SIZE);

    let result = integrate_brdf(NdotV, roughness);

    let idx = id.y * PADDED_ROW_ELEMENTS + id.x;
    output_buffer[idx] = vec4(result.x, result.y, 0.0, 1.0);
}
```

### Irradiance Map Compute Shader

- Cosine-weighted hemisphere sampling
- 256 samples per pixel
- All 6 faces in single dispatch
- Procedural sky gradient

### Prefilter Map Compute Shader

- GGX importance sampling
- Adaptive sample count (512 for smooth, 256 for rough)
- Per-mip-level dispatch (different sizes)
- 5 mip levels covering roughness 0.0-1.0

---

## Files Modified

| File | Changes |
|------|---------|
| `crates/vibe-renderer/src/brdf_lut.rs` | Added `generate_gpu()` with inline compute shader |
| `crates/vibe-renderer/src/irradiance.rs` | Added `generate_gpu_procedural()` with inline compute shader |
| `crates/vibe-renderer/src/prefilter.rs` | Added `generate_gpu_procedural()` and `generate_mip_level_gpu()` |

---

## Results

### Performance

| Metric | Before | After | Improvement |
|--------|--------|-------|-------------|
| Startup Time | 38+ seconds | <1 second | 97%+ |
| BRDF LUT | ~10s | <50ms | 200× |
| Irradiance | ~8s | <50ms | 160× |
| Prefilter | ~20s | <200ms | 100× |

### Quality

| Metric | Before | After |
|--------|--------|-------|
| BRDF samples | 128 | 1024 |
| Irradiance samples | 64 | 256 |
| Prefilter samples | 64 | 256-512 |

Higher sample counts = better quality IBL with no performance penalty.

---

## Visual Verification

The IBL demo (`examples/ibl-demo`) shows:

- ✅ Chrome spheres reflect blue procedural sky
- ✅ Roughness variation shows correct blur levels
- ✅ Metallic variation transitions properly
- ✅ Gold/Copper spheres have correct tinted reflections
- ✅ Diffuse surfaces receive ambient lighting

---

## Technical Notes

### Row Padding

wgpu requires 256-byte row alignment for buffer copies:

```rust
let unpadded_bytes_per_row = size * bytes_per_pixel;
let padded_bytes_per_row = (unpadded_bytes_per_row + 255) / 256 * 256;
```

### f32 to f16 Conversion

Manual IEEE 754 half-precision conversion:

```rust
fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 31) & 1;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let mantissa = bits & 0x007F_FFFF;
    // ... conversion logic
}
```

### wgpu 28 API

Blocking poll uses new API:

```rust
device.poll(wgpu::PollType::wait_indefinitely());
```

---

## Future Enhancements

### Phase 4: Async Generation (Not Implemented)

- Generate IBL maps asynchronously during loading
- Use placeholder IBL until ready
- Zero blocking on main thread

### Phase 5: Disk Caching (Not Implemented)

- Cache generated textures to disk
- Fast reload on subsequent runs
- Content-addressed by environment hash

---

*Completed: January 2, 2026*
