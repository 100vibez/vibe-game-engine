# Vibe Engine PBR Rendering Pipeline

## Implementation Status

The Vibe Engine uses a **Forward PBR pipeline** with full physically-based rendering capabilities.

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         PBR Forward Pipeline                                 │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌─────────┐   ┌─────────┐   ┌─────────┐   ┌─────────┐   ┌─────────┐      │
│  │ Shadow  │──▶│   PBR   │──▶│ Skybox  │──▶│  Post-  │──▶│  Final  │      │
│  │  Pass   │   │ Forward │   │  Pass   │   │ Process │   │ Output  │      │
│  └─────────┘   └─────────┘   └─────────┘   └─────────┘   └─────────┘      │
│       │             │             │             │             │            │
│       ▼             ▼             ▼             ▼             ▼            │
│  Depth Map     HDR Color     Cube Map     SSAO/Bloom    sRGB Frame        │
│  (2048²)       (RGBA16F)                  Tone/FXAA                        │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Feature Status

| Feature | Status | Notes |
|---------|--------|-------|
| **Core Rendering** | | |
| Forward PBR | ✅ Complete | Cook-Torrance BRDF |
| HDR Rendering | ✅ Complete | RGBA16Float targets |
| Depth Testing | ✅ Complete | Depth32Float |
| Back-face Culling | ✅ Complete | CCW front face |
| **Lighting** | | |
| Directional Lights | ✅ Complete | Up to 4, with shadows |
| Point Lights | ✅ Complete | Up to 64, with attenuation |
| Spot Lights | ✅ Complete | Up to 32, with cone falloff |
| Ambient Light | ✅ Complete | Global fill |
| **PBR Materials** | | |
| Metallic-Roughness | ✅ Complete | glTF 2.0 workflow |
| Base Color Texture | ✅ Complete | With modulation |
| Normal Mapping | ✅ Complete | Tangent-space |
| Metallic-Roughness Texture | ✅ Complete | G=roughness, B=metallic |
| Emissive | ✅ Complete | HDR support |
| Ambient Occlusion | ✅ Complete | Texture-based |
| **Shadows** | | |
| Shadow Mapping | ✅ Complete | 2048×2048 default |
| PCF Filtering | ✅ Complete | 4 quality levels |
| Configurable Bias | ✅ Complete | Per-scene tuning |
| **IBL (Image-Based Lighting)** | | |
| BRDF LUT | ✅ Complete | GPU compute, 256×256 |
| Irradiance Map | ✅ Complete | GPU compute, 32×32×6 |
| Prefilter Map | ✅ Complete | GPU compute, 5 mip levels |
| Procedural Sky | ✅ Complete | Default environment |
| **Post-Processing** | | |
| SSAO | ✅ Complete | 16-64 samples |
| Bloom | ✅ Complete | 5 mip progressive blur |
| Tone Mapping | ✅ Complete | 5 operators |
| FXAA | ✅ Complete | 3 quality levels |
| Gamma Correction | ✅ Complete | Configurable gamma |
| **Other** | | |
| Skybox | ✅ Complete | Cube map rendering |
| Quality Presets | ✅ Complete | Low/Medium/High/Ultra |

---

## PBR Shading Model

### Cook-Torrance BRDF

The renderer implements the Cook-Torrance microfacet specular BRDF:

```
f(l,v) = D(h) × G(l,v) × F(v,h) / (4 × (n·l) × (n·v))
```

Where:
- **D** = GGX/Trowbridge-Reitz normal distribution
- **G** = Smith geometry function with Schlick-GGX
- **F** = Fresnel-Schlick approximation

### WGSL Implementation

```wgsl
fn distribution_ggx(N: vec3<f32>, H: vec3<f32>, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let NdotH = max(dot(N, H), 0.0);
    let NdotH2 = NdotH * NdotH;

    let num = a2;
    var denom = (NdotH2 * (a2 - 1.0) + 1.0);
    denom = PI * denom * denom;

    return num / max(denom, 0.0001);
}

fn geometry_smith(N: vec3<f32>, V: vec3<f32>, L: vec3<f32>, roughness: f32) -> f32 {
    let NdotV = max(dot(N, V), 0.0);
    let NdotL = max(dot(N, L), 0.0);
    let ggx_view = geometry_schlick_ggx(NdotV, roughness);
    let ggx_light = geometry_schlick_ggx(NdotL, roughness);
    return ggx_view * ggx_light;
}

fn fresnel_schlick(cos_theta: f32, F0: vec3<f32>) -> vec3<f32> {
    return F0 + (1.0 - F0) * pow(1.0 - cos_theta, 5.0);
}
```

---

## Lighting System

### Light Types

| Type | Max Count | Features |
|------|-----------|----------|
| Directional | 4 | Direction, color, intensity, shadows |
| Point | 64 | Position, range, color, intensity, attenuation |
| Spot | 32 | Position, direction, inner/outer cone, range |

### Light Uniform Buffer

```rust
pub struct LightingUniform {
    pub ambient_color: [f32; 3],
    pub ambient_intensity: f32,
    pub num_directional_lights: u32,
    pub num_point_lights: u32,
    pub num_spot_lights: u32,
    pub _padding: u32,
    pub directional_lights: [DirectionalLightUniform; 4],
    pub point_lights: [PointLightUniform; 64],
    pub spot_lights: [SpotLightUniform; 32],
}
```

### Attenuation

Point and spot lights use inverse-square falloff with smooth cutoff:

```wgsl
fn point_light_attenuation(distance: f32, range: f32) -> f32 {
    let distance_ratio = distance / range;
    let attenuation_factor = clamp(1.0 - distance_ratio * distance_ratio, 0.0, 1.0);
    let inverse_square = 1.0 / (distance * distance + 0.0001);
    return attenuation_factor * attenuation_factor * inverse_square;
}
```

---

## Shadow System

### Shadow Mapping

- **Resolution**: 2048×2048 (configurable)
- **Format**: Depth32Float
- **Filtering**: PCF with 4 quality levels

### PCF Quality Levels

| Level | Kernel | Samples | Description |
|-------|--------|---------|-------------|
| Hard | 1×1 | 1 | Sharp shadows, fastest |
| Low | 3×3 | 9 | Slightly soft |
| Medium | 5×5 | 25 | Default, good quality |
| High | 7×7 | 49 | Very soft, highest quality |

### Shadow Sampling

```wgsl
fn sample_shadow_pcf(world_pos: vec3<f32>) -> f32 {
    let light_pos = shadow_data.light_view_proj * vec4(world_pos, 1.0);
    let proj_coords = light_pos.xyz / light_pos.w;
    let uv = vec2(proj_coords.x * 0.5 + 0.5, proj_coords.y * -0.5 + 0.5);
    let current_depth = proj_coords.z - shadow_data.shadow_bias;

    var shadow = 0.0;
    let texel_size = 1.0 / shadow_data.shadow_map_size;

    // 5×5 PCF kernel
    for (var x = -2; x <= 2; x++) {
        for (var y = -2; y <= 2; y++) {
            let offset = vec2(f32(x), f32(y)) * texel_size;
            shadow += textureSampleCompare(shadow_texture, shadow_sampler, uv + offset, current_depth);
        }
    }
    return shadow / 25.0;
}
```

---

## Image-Based Lighting (IBL)

### Split-Sum Approximation

IBL uses the Epic Games split-sum approximation:

```
L_specular ≈ PrefilteredColor × (F0 × Scale + Bias)
```

### IBL Textures

| Texture | Size | Format | Generation |
|---------|------|--------|------------|
| BRDF LUT | 256×256 | RG16Float | GPU compute |
| Irradiance | 32×32×6 | RGBA16Float | GPU compute |
| Prefilter | 128×128×6 + 5 mips | RGBA16Float | GPU compute |

### IBL Sampling

```wgsl
fn sample_environment_specular(N: vec3<f32>, V: vec3<f32>, F0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let R = reflect(-V, N);
    let prefiltered = textureSampleLevel(prefilter_map, ibl_sampler, R, roughness * MAX_PREFILTER_MIP).rgb;
    let NdotV = max(dot(N, V), 0.0);
    let env_brdf = textureSample(brdf_lut, brdf_lut_sampler, vec2(NdotV, roughness)).rg;
    let F = fresnel_schlick_roughness(NdotV, F0, roughness);
    return prefiltered * (F * env_brdf.x + env_brdf.y);
}

fn sample_environment_diffuse(N: vec3<f32>, albedo: vec3<f32>, metallic: f32) -> vec3<f32> {
    let irradiance = textureSample(irradiance_map, ibl_sampler, N).rgb;
    let kD = (1.0 - metallic);
    return kD * albedo * irradiance / PI;
}
```

---

## Post-Processing Pipeline

### Pipeline Order

```
HDR Scene → SSAO → Bloom → Tone Mapping → FXAA → Gamma → Output
```

### SSAO

- **Algorithm**: Hemisphere sampling with noise
- **Samples**: 16 (Low), 32 (Medium), 64 (High)
- **Denoising**: Bilateral blur

### Bloom

- **Algorithm**: Progressive downsample/upsample (COD:AW method)
- **Mip Levels**: 5 (default)
- **Anti-firefly**: Karis 13-tap weighted average

### Tone Mapping

| Operator | Description |
|----------|-------------|
| ACES Filmic | Industry standard (default) |
| Reinhard | Simple, soft look |
| Reinhard Extended | With white point |
| Uncharted 2 | Filmic, warm colors |
| Linear | No mapping (debug) |

### FXAA

- **Quality Levels**: Low, Medium, High
- **Edge Detection**: Luminance contrast
- **Subpixel Quality**: Configurable

---

## Bind Group Layout

| Group | Binding | Resource | Stage |
|-------|---------|----------|-------|
| 0 | 0 | Camera Uniform | Vertex + Fragment |
| 1 | 0 | Lighting Uniform | Fragment |
| 2 | 0 | Model Uniform | Vertex + Fragment |
| 3 | 0 | Shadow Texture | Fragment |
| 3 | 1 | Shadow Sampler | Fragment |
| 3 | 2 | Shadow Data Uniform | Fragment |
| 4 | 0 | Base Color Texture | Fragment |
| 4 | 1 | Metallic-Roughness Texture | Fragment |
| 4 | 2 | Normal Texture | Fragment |
| 4 | 3 | Material Sampler | Fragment |
| 5 | 0 | BRDF LUT | Fragment |
| 5 | 1 | BRDF LUT Sampler | Fragment |
| 5 | 2 | Irradiance Map | Fragment |
| 5 | 3 | IBL Sampler | Fragment |
| 5 | 4 | Prefilter Map | Fragment |

---

## Quality Presets

| Preset | Shadows | SSAO | Bloom | FXAA |
|--------|---------|------|-------|------|
| Low | 1024, Hard | Off | 3 mips | Low |
| Medium | 2048, PCF 3×3 | 16 samples | 4 mips | Medium |
| High | 2048, PCF 5×5 | 32 samples | 5 mips | High |
| Ultra | 4096, PCF 7×7 | 64 samples | 6 mips | High |

---

## Future Roadmap

### Planned Features

| Feature | Priority | Status |
|---------|----------|--------|
| TAA (Temporal AA) | High | Planned |
| SSR (Screen-Space Reflections) | High | Planned |
| Volumetric Lighting | High | Planned |
| Clustered Lighting | High | Planned |
| Cascaded Shadow Maps | Medium | Partial |
| Contact Shadows | Medium | Planned |
| Fog | Medium | Planned |
| Clearcoat Material | Low | Planned |
| Anisotropic | Low | Planned |
| Subsurface Scattering | Low | Planned |

See [Rendering Roadmap](../../devlog/04-roadmap/rendering.md) for detailed plans.

---

## References

- [Learn OpenGL: PBR](https://learnopengl.com/PBR/Theory)
- [Filament Documentation](https://google.github.io/filament/Filament.html)
- [Real Shading in Unreal Engine 4](https://blog.selfshadow.com/publications/s2013-shading-course/)
- [Call of Duty: Advanced Warfare Bloom](http://www.iryoku.com/next-generation-post-processing-in-call-of-duty-advanced-warfare)

---

*Last Updated: January 2026*
