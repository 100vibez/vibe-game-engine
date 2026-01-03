# Image-Based Lighting (IBL)

Image-Based Lighting provides realistic environment lighting by using pre-computed textures to simulate how light from the environment illuminates objects. Vibe Engine implements a full IBL pipeline using the **split-sum approximation** for real-time performance.

## Overview

IBL in Vibe consists of three pre-computed textures:

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         IBL Texture Components                               │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐             │
│  │    BRDF LUT     │  │  Irradiance Map │  │  Prefilter Map  │             │
│  │   (256×256)     │  │  (32×32×6)      │  │  (128×128×6)    │             │
│  │                 │  │                 │  │   + 5 mips      │             │
│  │  ┌───────────┐  │  │  ┌───────────┐  │  │  ┌───────────┐  │             │
│  │  │ NdotV →   │  │  │  │  Diffuse  │  │  │  │ Specular  │  │             │
│  │  │ Roughness │  │  │  │Environment│  │  │  │ Blur per  │  │             │
│  │  │    ↓      │  │  │  │  Lighting │  │  │  │ Roughness │  │             │
│  │  │ Scale+Bias│  │  │  │           │  │  │  │           │  │             │
│  │  └───────────┘  │  │  └───────────┘  │  │  └───────────┘  │             │
│  └─────────────────┘  └─────────────────┘  └─────────────────┘             │
│         │                    │                    │                        │
│         └────────────────────┴────────────────────┘                        │
│                              │                                              │
│                              ▼                                              │
│                    ┌─────────────────┐                                     │
│                    │  Final IBL =    │                                     │
│                    │  Diffuse +      │                                     │
│                    │  Specular       │                                     │
│                    └─────────────────┘                                     │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

## The Split-Sum Approximation

The specular IBL integral is computationally expensive:

```
L_specular = ∫ L_i(l) × f(l,v) × (n·l) dl
```

The **split-sum approximation** (Epic Games, UE4) splits this into two parts:

1. **Pre-filtered Environment Map** - Environment convolved with GGX distribution
2. **BRDF Integration LUT** - Pre-computed BRDF response

```
L_specular ≈ PrefilteredColor × (F0 × Scale + Bias)
```

## BRDF Lookup Table (LUT)

The BRDF LUT stores pre-integrated specular BRDF values indexed by:
- **X axis**: NdotV (view angle with normal)
- **Y axis**: Roughness

### Output Channels

| Channel | Value | Usage |
|---------|-------|-------|
| R | Scale | Multiplied with F0 |
| G | Bias | Added after scaling |

### Generation (GPU Compute)

```rust
// Generated at startup via GPU compute shader
let brdf_lut = BrdfLut::generate(&device, &queue);
```

**Shader Implementation:**
```wgsl
// Importance sampling with Hammersley sequence
fn integrate_brdf(NdotV: f32, roughness: f32) -> vec2<f32> {
    var A = 0.0;  // Scale
    var B = 0.0;  // Bias

    for (var i = 0u; i < SAMPLE_COUNT; i++) {
        let xi = hammersley(i, SAMPLE_COUNT);
        let H = importance_sample_ggx(xi, roughness);
        let L = reflect(-V, H);

        let NdotL = max(L.z, 0.0);
        let NdotH = max(H.z, 0.0);
        let VdotH = max(dot(V, H), 0.0);

        if (NdotL > 0.0) {
            let G = geometry_smith(NdotV, NdotL, roughness);
            let G_Vis = (G * VdotH) / (NdotH * NdotV);
            let Fc = pow(1.0 - VdotH, 5.0);

            A += (1.0 - Fc) * G_Vis;
            B += Fc * G_Vis;
        }
    }

    return vec2(A, B) / f32(SAMPLE_COUNT);
}
```

## Irradiance Map

The irradiance map stores pre-convolved diffuse lighting from the environment. It represents the integral of incoming radiance weighted by a cosine lobe (Lambertian BRDF).

### Properties

| Property | Value |
|----------|-------|
| Resolution | 32×32 per face |
| Format | RGBA16Float |
| Faces | 6 (cube map) |
| Samples | 256 per pixel |

### Sampling

```wgsl
fn sample_environment_diffuse(N: vec3<f32>, albedo: vec3<f32>, metallic: f32) -> vec3<f32> {
    let irradiance = textureSample(irradiance_map, ibl_sampler, N).rgb;
    let kD = (1.0 - metallic);  // Metals have no diffuse
    return kD * albedo * irradiance / PI;
}
```

## Pre-filtered Environment Map

The pre-filtered map stores the environment convolved with the GGX distribution at different roughness levels, stored in mip levels:

| Mip Level | Roughness | Description |
|-----------|-----------|-------------|
| 0 | 0.0 | Mirror reflection |
| 1 | 0.25 | Slight blur |
| 2 | 0.5 | Medium blur |
| 3 | 0.75 | Heavy blur |
| 4 | 1.0 | Maximum blur |

### Properties

| Property | Value |
|----------|-------|
| Base Resolution | 128×128 per face |
| Format | RGBA16Float |
| Mip Levels | 5 |
| Samples | 256-512 per pixel (adaptive) |

### Sampling

```wgsl
fn sample_prefiltered(R: vec3<f32>, roughness: f32) -> vec3<f32> {
    let mip = roughness * MAX_PREFILTER_MIP;
    return textureSampleLevel(prefilter_map, ibl_sampler, R, mip).rgb;
}
```

## Full IBL Calculation

The complete IBL contribution in the PBR shader:

```wgsl
// Specular IBL
fn sample_environment_specular(N: vec3<f32>, V: vec3<f32>, F0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let R = reflect(-V, N);
    let prefiltered = sample_prefiltered(R, roughness);

    let NdotV = max(dot(N, V), 0.0);
    let env_brdf = sample_brdf_lut(NdotV, roughness);

    let F = fresnel_schlick_roughness(NdotV, F0, roughness);
    return prefiltered * (F * env_brdf.x + env_brdf.y);
}

// In fragment shader:
let ibl_specular = sample_environment_specular(N, V, F0, roughness);
let ibl_diffuse = sample_environment_diffuse(N, albedo, metallic);
color += ibl_specular + ibl_diffuse;
```

## GPU Compute Generation

All IBL textures are generated on GPU for fast startup:

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                    IBL Generation Pipeline (GPU)                             │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐       │
│  │ Compute Shader  │     │ Storage Buffer  │     │  Final Texture  │       │
│  │ (WGSL inline)   │────▶│  (vec4<f32>)    │────▶│  (RGBA16Float)  │       │
│  └─────────────────┘     └─────────────────┘     └─────────────────┘       │
│                                 │                                           │
│                                 ▼                                           │
│                          ┌─────────────┐                                   │
│                          │ f32 → f16   │                                   │
│                          │ Conversion  │                                   │
│                          └─────────────┘                                   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Why Buffer-Based?

WebGPU storage textures are not filterable. The solution:
1. Compute shader writes to storage buffer
2. Buffer data read back via staging buffer
3. Convert f32 → f16
4. Upload to filterable RGBA16Float texture

### Performance

| Texture | CPU Time (old) | GPU Time (new) | Improvement |
|---------|---------------|----------------|-------------|
| BRDF LUT | ~10s | <100ms | 100x |
| Irradiance | ~8s | <100ms | 80x |
| Prefilter | ~20s | <300ms | 66x |
| **Total** | **38+ seconds** | **<1 second** | **97%+** |

## Procedural Sky Environment

When no HDRI is loaded, Vibe uses a procedural sky:

```wgsl
fn sample_procedural_sky(direction: vec3<f32>) -> vec3<f32> {
    let sky_zenith = vec3<f32>(0.15, 0.35, 0.65);   // Deep blue
    let sky_horizon = vec3<f32>(0.55, 0.75, 0.95); // Light blue
    let ground_color = vec3<f32>(0.25, 0.22, 0.20); // Brown-gray

    let y = direction.y;
    if (y > 0.0) {
        return mix(sky_horizon, sky_zenith, sqrt(y));
    } else {
        return mix(sky_horizon, ground_color, sqrt(-y));
    }
}
```

## Bind Group Layout

IBL textures are bound to group 5:

```wgsl
@group(5) @binding(0) var brdf_lut: texture_2d<f32>;
@group(5) @binding(1) var brdf_lut_sampler: sampler;
@group(5) @binding(2) var irradiance_map: texture_cube<f32>;
@group(5) @binding(3) var ibl_sampler: sampler;
@group(5) @binding(4) var prefilter_map: texture_cube<f32>;
```

## Visual Results

| Material | Without IBL | With IBL |
|----------|-------------|----------|
| Chrome (metallic=1, roughness=0) | Black | Mirror sky reflection |
| Rough metal (metallic=1, roughness=0.8) | Dark gray | Soft sky tint |
| Plastic (metallic=0, roughness=0.3) | Flat color | Subtle reflections + ambient |
| Matte (metallic=0, roughness=1) | Flat color | Diffuse environment lighting |

## References

- [Learn OpenGL: Specular IBL](https://learnopengl.com/PBR/IBL/Specular-IBL)
- [Real Shading in Unreal Engine 4](https://blog.selfshadow.com/publications/s2013-shading-course/)
- [Filament: Image-Based Lights](https://google.github.io/filament/Filament.html#lighting/imagebasedlights)
