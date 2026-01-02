# IBL (Image-Based Lighting) Implementation

**Status:** Functional but requires GPU migration (CRITICAL)

**Original Issue:** IBL infrastructure existed but environment reflections were not showing on metallic surfaces in demos.

**Current Issue:** IBL precomputation runs on CPU, causing 38+ second startup times. **This is unacceptable for a real-time game engine targeting 60 FPS.**

---

## Problem Analysis

During testing, the `ibl-demo` and `skybox-demo` showed metallic spheres without proper environment reflections. The skybox was visible as background but not reflected on metallic surfaces.

### Initial State

The engine had **most IBL infrastructure built but not connected**:

| Component | Status | File |
|-----------|--------|------|
| BRDF LUT generation | Done | `brdf_lut.rs` |
| Irradiance map generation | Done | `irradiance.rs` |
| Prefilter map generation | Done | `prefilter.rs` |
| IBL bind group layout | Defined | `PbrPipeline::create_ibl_bind_group_layout()` |
| IBL shader functions | Written but commented out | `pbr_forward.wgsl` |
| Skybox cubemap | Stored | `AutoRenderState::skybox_default_cube_map` |
| IBL bind group in pipeline | **Missing** | Pipeline layout didn't include group 5 |
| Skybox texture shared with PBR | **Missing** | Not connected |

---

## Implementation: Full IBL with Split-Sum Approximation

Full IBL implementation using:
- **BRDF LUT** (512x512 RG16Float) - Pre-computed specular BRDF integration
- **Irradiance Map** (32x32 per face) - Pre-convolved diffuse environment lighting
- **Prefilter Map** (256x256 base, 6 mip levels) - Pre-filtered specular with roughness-based mip sampling

### Step 1: Updated PbrPipeline (pbr_pipeline.rs)

- Changed `skybox_bind_group_layout` to use full IBL layout
- Uses `create_ibl_bind_group_layout()` which includes:
  - Binding 0-1: BRDF LUT texture + sampler
  - Binding 2-3: Irradiance map + sampler
  - Binding 4: Prefilter map (shares sampler with irradiance)
- Pipeline layout now has 6 bind groups (0-5)

### Step 2: Updated PBR Shader (pbr_forward.wgsl)

Added bind group 5 declarations:
```wgsl
@group(5) @binding(0) var brdf_lut: texture_2d<f32>;
@group(5) @binding(1) var brdf_lut_sampler: sampler;
@group(5) @binding(2) var irradiance_map: texture_cube<f32>;
@group(5) @binding(3) var ibl_sampler: sampler;
@group(5) @binding(4) var prefilter_map: texture_cube<f32>;
```

Enabled IBL sampling functions:
```wgsl
fn sample_brdf_lut(NdotV: f32, roughness: f32) -> vec2<f32> {
    let uv = vec2<f32>(NdotV, roughness);
    return textureSample(brdf_lut, brdf_lut_sampler, uv).rg;
}

fn sample_prefiltered(R: vec3<f32>, roughness: f32) -> vec3<f32> {
    let mip = roughness * MAX_PREFILTER_MIP;
    return textureSampleLevel(prefilter_map, ibl_sampler, R, mip).rgb;
}

fn sample_irradiance(N: vec3<f32>) -> vec3<f32> {
    return textureSample(irradiance_map, ibl_sampler, N).rgb;
}
```

Updated environment sampling to use split-sum approximation:
```wgsl
fn sample_environment_specular(R: vec3<f32>, roughness: f32, NdotV: f32, F0: vec3<f32>) -> vec3<f32> {
    let prefiltered = sample_prefiltered(R, roughness);
    let brdf = sample_brdf_lut(NdotV, roughness);
    let F = fresnel_schlick_roughness(NdotV, F0, roughness);
    return prefiltered * (F * brdf.x + brdf.y);
}

fn sample_environment_diffuse(N: vec3<f32>) -> vec3<f32> {
    return sample_irradiance(N);
}
```

### Step 3: IBL Texture Generation in AutoRender (auto_render.rs)

Added IBL texture fields:
```rust
pub brdf_lut: BrdfLut,
pub irradiance_map: IrradianceMap,
pub prefilter_map: PrefilterMap,
pub ibl_bind_group: wgpu::BindGroup,
```

Generated IBL textures at startup:
```rust
let brdf_lut = BrdfLut::generate(&context.device, &context.queue);
let irradiance_map = IrradianceMap::default_procedural(&context.device, &context.queue);
let prefilter_map = PrefilterMap::generate(&context.device, &context.queue, &default_cube_map);

let ibl_bind_group = PbrPipeline::create_ibl_bind_group(
    &context.device,
    &pbr_pipeline.skybox_bind_group_layout,
    &brdf_lut,
    &irradiance_map,
    &prefilter_map,
);
```

---

## Files Modified

| File | Changes |
|------|---------|
| `crates/vibe-renderer/src/pbr_pipeline.rs` | Use full IBL bind group layout for group 5 |
| `crates/vibe-renderer/src/shaders/pbr_forward.wgsl` | Enable IBL sampling functions, use split-sum |
| `crates/vibe-engine/src/auto_render.rs` | Generate IBL textures, create bind group |

---

## Result

- Chrome/metallic spheres properly reflect the blue procedural sky and green ground
- Rougher surfaces show appropriate blur (via prefilter mip levels)
- Diffuse materials receive ambient lighting from irradiance map
- Physically accurate Fresnel using BRDF LUT
- IBL demo shows proper environment reflections matching industry-standard PBR

---

## Technical Details

### Split-Sum Approximation

The specular IBL uses the split-sum approximation (Epic Games, UE4):
1. **Prefiltered Environment Map**: Environment pre-convolved at different roughness levels stored in mip chain
2. **BRDF LUT**: 2D lookup table storing the integral of the specular BRDF, indexed by (NdotV, roughness)

Final specular = `prefiltered * (F * brdf.x + brdf.y)`

### Diffuse IBL

Uses irradiance map - the environment pre-convolved with a cosine lobe for Lambertian diffuse.

---

## Cleanup

Removed dead code during implementation:
- Deleted `crates/vibe-renderer/src/systems/auto_render.rs` (310 lines of obsolete prototype, never imported)

---

## CRITICAL: GPU Migration Roadmap

### Problem

The current IBL implementation performs all precomputation on the **CPU**:
- BRDF LUT: 256×256×128 samples = ~8M operations
- Irradiance Map: 32×32×6 faces×64 samples = ~400K operations
- Prefilter Map: 128×128×5 mips×6 faces×64 samples = ~31M operations

This caused **38+ second startup times** before temporary mitigation (reduced sample counts).

### Principle

**Nothing rendering-specific should ever run on the CPU.** A game engine must maintain 60 FPS (16.6ms per frame). CPU-based texture generation is fundamentally wrong.

### Temporary Mitigation (Applied)

Reduced default sample counts to achieve acceptable startup:
- BRDF: 512→256 size, 1024→128 samples
- Irradiance: 512→64 samples
- Prefilter: 256→128 size, 512→64 samples

**This is a band-aid, not a solution.**

### GPU Migration Plan

#### Phase 1: BRDF LUT Compute Shader
**Priority:** High | **Complexity:** Low

1. Create `brdf_lut.wgsl` compute shader
   - Workgroup size: 8×8
   - Dispatch: (size/8, size/8, 1)
   - Direct importance sampling in shader
2. Replace `generate_brdf_lut_data()` CPU function
3. Use storage texture for output

```wgsl
@compute @workgroup_size(8, 8, 1)
fn generate_brdf_lut(@builtin(global_invocation_id) id: vec3<u32>) {
    let uv = vec2<f32>(id.xy) / vec2<f32>(textureDimensions(output));
    let NdotV = uv.x;
    let roughness = uv.y;

    // Importance sample GGX, integrate BRDF
    var scale = 0.0;
    var bias = 0.0;
    for (var i = 0u; i < SAMPLE_COUNT; i++) {
        // Hammersley sequence + importance sampling
        // ...
    }

    textureStore(output, id.xy, vec4(scale, bias, 0.0, 1.0));
}
```

#### Phase 2: Irradiance Map Compute Shader
**Priority:** High | **Complexity:** Medium

1. Create `irradiance.wgsl` compute shader
2. Sample source cubemap, convolve with cosine lobe
3. Output to cubemap faces via layered rendering or 6 dispatches

#### Phase 3: Prefilter Map Compute Shader
**Priority:** High | **Complexity:** High

1. Create `prefilter.wgsl` compute shader
2. Generate each mip level with appropriate roughness
3. Use importance sampling for GGX distribution
4. Handle cubemap face seams properly

#### Phase 4: Async Generation
**Priority:** Medium | **Complexity:** Medium

1. Generate IBL maps asynchronously during loading screen
2. Use placeholder (black/white) IBL until generation complete
3. Swap in generated textures when ready

#### Phase 5: Disk Caching
**Priority:** Low | **Complexity:** Low

1. Cache generated IBL textures to disk (KTX2 format)
2. Load cached textures on subsequent runs
3. Invalidate cache when source environment changes

### Files to Create/Modify

| File | Action |
|------|--------|
| `crates/vibe-renderer/src/shaders/brdf_lut.wgsl` | Create compute shader |
| `crates/vibe-renderer/src/shaders/irradiance.wgsl` | Create compute shader |
| `crates/vibe-renderer/src/shaders/prefilter.wgsl` | Create compute shader |
| `crates/vibe-renderer/src/brdf_lut.rs` | Replace CPU with GPU dispatch |
| `crates/vibe-renderer/src/irradiance.rs` | Replace CPU with GPU dispatch |
| `crates/vibe-renderer/src/prefilter.rs` | Replace CPU with GPU dispatch |

### Expected Results

- **Startup time:** 38s → <100ms
- **Quality:** Can restore high sample counts (1024+) with GPU
- **Scalability:** Higher resolution IBL maps feasible
- **Architecture:** Proper separation of CPU/GPU responsibilities

### References

- [GPU Gems: Efficient GPU-Based Texture Tools](https://developer.nvidia.com/gpugems)
- [Filament: IBL Guide](https://google.github.io/filament/Filament.html#lighting/imagebasedlights)
- [LearnOpenGL: Specular IBL](https://learnopengl.com/PBR/IBL/Specular-IBL)

---

*Created: January 2026*
*IBL Connected: January 2026*
*GPU Migration: Pending (CRITICAL)*
