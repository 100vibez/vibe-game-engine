# Material System

Vibe Engine uses a physically-based rendering (PBR) material system based on the metallic-roughness workflow, fully compatible with glTF 2.0 materials.

## Material Properties

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                        PBR Material Properties                               │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐    ┌─────────────┐  │
│  │ Base Color  │    │  Metallic   │    │  Roughness  │    │   Normal    │  │
│  │   (RGBA)    │    │   (0-1)     │    │   (0-1)     │    │   Map       │  │
│  └─────────────┘    └─────────────┘    └─────────────┘    └─────────────┘  │
│        │                  │                  │                  │          │
│        └──────────────────┴──────────────────┴──────────────────┘          │
│                                    │                                        │
│                                    ▼                                        │
│                          ┌─────────────────┐                               │
│                          │   PBR Shader    │                               │
│                          │  Cook-Torrance  │                               │
│                          └─────────────────┘                               │
│                                    │                                        │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐                     │
│  │  Emissive   │    │  Ambient    │    │   Alpha     │                     │
│  │   (RGB)     │───▶│  Occlusion  │───▶│   Cutoff    │                     │
│  └─────────────┘    └─────────────┘    └─────────────┘                     │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Core Properties

### Base Color (Albedo)

The base color of the material, representing:
- **For dielectrics**: The diffuse color
- **For metals**: The specular (reflection) color

```rust
use vibe_renderer::Material;

let material = Material {
    base_color: Vec4::new(1.0, 0.0, 0.0, 1.0),  // Red
    ..Default::default()
};
```

| Channel | Purpose |
|---------|---------|
| RGB | Color (linear space) |
| A | Opacity (1.0 = opaque) |

### Metallic

Controls whether the surface is a dielectric (0.0) or metal (1.0):

| Value | Material Type | Examples |
|-------|---------------|----------|
| 0.0 | Dielectric | Plastic, wood, skin, fabric |
| 1.0 | Metal | Gold, silver, copper, steel |
| 0.0-1.0 | Transitional | Dirty/weathered metals |

```rust
let gold = Material {
    base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
    metallic: 1.0,
    roughness: 0.3,
    ..Default::default()
};
```

### Roughness

Controls surface microsurface detail:

| Value | Appearance | Examples |
|-------|------------|----------|
| 0.0 | Mirror-smooth | Chrome, polished metal |
| 0.3 | Slightly rough | Brushed metal, glossy plastic |
| 0.5 | Medium | Leather, semi-gloss paint |
| 0.8 | Rough | Concrete, matte paint |
| 1.0 | Very rough | Raw stone, chalk |

```rust
let matte_plastic = Material {
    base_color: Vec4::new(0.8, 0.2, 0.2, 1.0),
    metallic: 0.0,
    roughness: 0.8,
    ..Default::default()
};
```

## Texture Maps

### Base Color Texture

Albedo texture multiplied with base color:

```rust
let textured_material = Material {
    base_color: Vec4::ONE,  // Modulation
    base_color_texture: Some(albedo_handle),
    ..Default::default()
};
```

### Metallic-Roughness Texture

Combined texture following glTF 2.0 convention:

| Channel | Data |
|---------|------|
| R | (unused) |
| G | Roughness |
| B | Metallic |
| A | (unused) |

```rust
let pbr_material = Material {
    metallic: 1.0,    // Multiplied with texture
    roughness: 1.0,   // Multiplied with texture
    metallic_roughness_texture: Some(mr_handle),
    ..Default::default()
};
```

### Normal Map

Tangent-space normal map for surface detail:

```rust
let detailed_material = Material {
    normal_texture: Some(normal_handle),
    normal_scale: 1.0,  // Strength (0.0 = flat, 1.0 = full)
    ..Default::default()
};
```

Normal map encoding:
- RGB [0,1] → XYZ [-1,1]
- Blue channel (Z) should be predominantly white (pointing up)

### Emissive Map

Self-illumination for glowing surfaces:

```rust
let glowing_material = Material {
    emissive_color: Vec3::new(1.0, 0.5, 0.0),  // Orange glow
    emissive_strength: 5.0,  // HDR intensity
    emissive_texture: Some(emissive_handle),
    ..Default::default()
};
```

### Ambient Occlusion Map

Baked ambient shadows in crevices:

```rust
let detailed_material = Material {
    occlusion_texture: Some(ao_handle),
    ao_strength: 1.0,  // Effect strength
    ..Default::default()
};
```

AO is stored in the R channel and multiplied with ambient/IBL lighting.

## Alpha Modes

### Opaque (Default)

Fully opaque, alpha channel ignored:

```rust
let opaque = Material {
    base_color: Vec4::new(1.0, 0.0, 0.0, 1.0),
    alpha_mode: AlphaMode::Opaque,
    ..Default::default()
};
```

### Alpha Cutoff (Mask)

Binary transparency using alpha threshold:

```rust
let foliage = Material {
    base_color_texture: Some(leaf_texture),
    alpha_mode: AlphaMode::Mask,
    alpha_cutoff: 0.5,  // Pixels with alpha < 0.5 are discarded
    ..Default::default()
};
```

In shader:
```wgsl
if (alpha < alpha_cutoff) {
    discard;
}
```

### Alpha Blend (Planned)

True transparency with blending (requires sorting).

## Material Definition

### Full Material Structure

```rust
pub struct Material {
    // Base color
    pub base_color: Vec4,
    pub base_color_texture: Option<Handle<Texture>>,

    // PBR properties
    pub metallic: f32,
    pub roughness: f32,
    pub metallic_roughness_texture: Option<Handle<Texture>>,

    // Normal mapping
    pub normal_texture: Option<Handle<Texture>>,
    pub normal_scale: f32,

    // Emission
    pub emissive_color: Vec3,
    pub emissive_strength: f32,
    pub emissive_texture: Option<Handle<Texture>>,

    // Ambient occlusion
    pub occlusion_texture: Option<Handle<Texture>>,
    pub ao_strength: f32,

    // Transparency
    pub alpha_mode: AlphaMode,
    pub alpha_cutoff: f32,

    // Rendering flags
    pub double_sided: bool,
    pub unlit: bool,
}
```

### Default Material

```rust
impl Default for Material {
    fn default() -> Self {
        Self {
            base_color: Vec4::new(1.0, 1.0, 1.0, 1.0),  // White
            metallic: 0.0,          // Dielectric
            roughness: 0.5,         // Medium rough
            normal_scale: 1.0,
            emissive_color: Vec3::ZERO,
            emissive_strength: 0.0,
            ao_strength: 1.0,
            alpha_mode: AlphaMode::Opaque,
            alpha_cutoff: 0.5,
            double_sided: false,
            unlit: false,
            // Textures: None
        }
    }
}
```

## Common Material Presets

### Metals

```rust
// Polished Gold
Material {
    base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
    metallic: 1.0,
    roughness: 0.1,
    ..Default::default()
}

// Brushed Steel
Material {
    base_color: Vec4::new(0.8, 0.8, 0.85, 1.0),
    metallic: 1.0,
    roughness: 0.4,
    ..Default::default()
}

// Copper
Material {
    base_color: Vec4::new(0.95, 0.64, 0.54, 1.0),
    metallic: 1.0,
    roughness: 0.25,
    ..Default::default()
}
```

### Dielectrics

```rust
// Glossy Plastic
Material {
    base_color: Vec4::new(0.8, 0.1, 0.1, 1.0),
    metallic: 0.0,
    roughness: 0.2,
    ..Default::default()
}

// Matte Rubber
Material {
    base_color: Vec4::new(0.1, 0.1, 0.1, 1.0),
    metallic: 0.0,
    roughness: 0.9,
    ..Default::default()
}

// Wood
Material {
    base_color: Vec4::new(0.6, 0.4, 0.2, 1.0),
    metallic: 0.0,
    roughness: 0.7,
    ..Default::default()
}
```

## Shader Integration

### Material Uniform Buffer

```wgsl
struct ModelUniform {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
    base_color: vec4<f32>,
    // x = metallic, y = roughness, z = emissive_strength, w = normal_scale
    metallic_roughness: vec4<f32>,
    emissive_color: vec4<f32>,
    // x = texture_flags (as u32), y = ao_strength, z = alpha_cutoff
    texture_params: vec4<f32>,
}
```

### Texture Flags

```wgsl
const HAS_BASE_COLOR_TEXTURE: u32 = 1u;
const HAS_METALLIC_ROUGHNESS_TEXTURE: u32 = 2u;
const HAS_NORMAL_TEXTURE: u32 = 4u;
const HAS_EMISSIVE_TEXTURE: u32 = 8u;
const HAS_OCCLUSION_TEXTURE: u32 = 16u;

fn has_texture(flags: u32, flag: u32) -> bool {
    return (flags & flag) != 0u;
}
```

### Material Sampling

```wgsl
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let texture_flags = get_texture_flags();

    // Base color
    var base_color = model.base_color;
    if (has_texture(texture_flags, HAS_BASE_COLOR_TEXTURE)) {
        base_color *= textureSample(base_color_texture, sampler, in.uv);
    }

    // Metallic-Roughness
    var metallic = model.metallic_roughness.x;
    var roughness = model.metallic_roughness.y;
    if (has_texture(texture_flags, HAS_METALLIC_ROUGHNESS_TEXTURE)) {
        let mr = textureSample(metallic_roughness_texture, sampler, in.uv);
        roughness *= mr.g;
        metallic *= mr.b;
    }

    // Normal mapping
    var N = normalize(in.world_normal);
    if (has_texture(texture_flags, HAS_NORMAL_TEXTURE)) {
        N = apply_normal_mapping(in.world_tangent, N, in.bitangent_sign, in.uv);
    }

    // ... PBR lighting calculation ...
}
```

## glTF 2.0 Compatibility

Vibe materials are fully compatible with glTF 2.0:

| glTF Property | Vibe Property |
|---------------|---------------|
| baseColorFactor | base_color |
| baseColorTexture | base_color_texture |
| metallicFactor | metallic |
| roughnessFactor | roughness |
| metallicRoughnessTexture | metallic_roughness_texture |
| normalTexture | normal_texture |
| normalTexture.scale | normal_scale |
| occlusionTexture | occlusion_texture |
| occlusionTexture.strength | ao_strength |
| emissiveFactor | emissive_color |
| emissiveTexture | emissive_texture |
| alphaMode | alpha_mode |
| alphaCutoff | alpha_cutoff |
| doubleSided | double_sided |

## Best Practices

1. **Use PBR texture packing** - Combine metallic/roughness/AO when possible
2. **Keep roughness > 0** - Pure 0.0 roughness can cause artifacts
3. **Validate metal colors** - Real metals have specific color ranges
4. **Use normal maps sparingly** - They add shader cost
5. **Bake AO when possible** - Better quality than runtime SSAO
6. **Test across lighting** - Materials should look good in all conditions
