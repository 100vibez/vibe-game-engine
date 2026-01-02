# IBL (Image-Based Lighting) Implementation

**Status:** Complete (Full IBL)

**Issue:** IBL infrastructure existed but environment reflections were not showing on metallic surfaces in demos.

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

*Created: January 2026*
*Completed: January 2026 (Full IBL implementation)*
