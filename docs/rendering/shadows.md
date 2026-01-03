# Shadow System

Vibe Engine implements real-time shadow mapping with Percentage-Closer Filtering (PCF) for soft shadow edges. The system supports directional light shadows with configurable quality settings.

## Overview

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         Shadow Mapping Pipeline                              │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  1. Shadow Pass                    2. Main Pass                             │
│  ┌─────────────────────┐           ┌─────────────────────┐                  │
│  │ Render scene from   │           │ Sample shadow map   │                  │
│  │ light's perspective │──────────▶│ to determine if     │                  │
│  │ (depth only)        │           │ pixel is in shadow  │                  │
│  └─────────────────────┘           └─────────────────────┘                  │
│           │                                  │                              │
│           ▼                                  ▼                              │
│  ┌─────────────────────┐           ┌─────────────────────┐                  │
│  │   Shadow Map        │           │   Shadow Factor     │                  │
│  │   (Depth Texture)   │           │   0.0 = shadowed    │                  │
│  │   2048×2048         │           │   1.0 = lit         │                  │
│  └─────────────────────┘           └─────────────────────┘                  │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Shadow Map Generation

### Shadow Pass

The shadow pass renders the scene from the light's point of view, storing only depth:

```wgsl
// shadow.wgsl - Vertex shader
@vertex
fn vs_main(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return light_view_proj * model * vec4<f32>(position, 1.0);
}

// Fragment shader outputs nothing (depth-only)
@fragment
fn fs_main() {}
```

### Light Space Matrix

For directional lights, an orthographic projection is used:

```rust
fn calculate_light_view_proj(
    light_direction: Vec3,
    scene_bounds: AABB,
) -> Mat4 {
    // View matrix looking along light direction
    let light_pos = scene_center - light_direction * scene_radius;
    let view = Mat4::look_at_rh(light_pos, scene_center, Vec3::Y);

    // Orthographic projection covering scene bounds
    let proj = Mat4::orthographic_rh(
        -scene_radius, scene_radius,  // left, right
        -scene_radius, scene_radius,  // bottom, top
        0.1, scene_radius * 2.0,      // near, far
    );

    proj * view
}
```

## Shadow Sampling

### Basic Shadow Test

```wgsl
fn sample_shadow_basic(world_pos: vec3<f32>) -> f32 {
    // Transform to light space
    let light_pos = shadow_data.light_view_proj * vec4(world_pos, 1.0);
    let proj_coords = light_pos.xyz / light_pos.w;

    // Convert to texture coordinates [0, 1]
    let uv = vec2(
        proj_coords.x * 0.5 + 0.5,
        proj_coords.y * -0.5 + 0.5  // Y flipped
    );

    // Sample shadow map
    let shadow_depth = textureSample(shadow_map, shadow_sampler, uv).r;
    let current_depth = proj_coords.z - bias;

    // Compare depths
    return select(0.0, 1.0, current_depth <= shadow_depth);
}
```

### Percentage-Closer Filtering (PCF)

PCF samples multiple points around the pixel to create soft shadow edges:

```wgsl
fn sample_shadow_pcf(world_pos: vec3<f32>) -> f32 {
    let light_pos = shadow_data.light_view_proj * vec4(world_pos, 1.0);
    let proj_coords = light_pos.xyz / light_pos.w;

    let uv = vec2(
        proj_coords.x * 0.5 + 0.5,
        proj_coords.y * -0.5 + 0.5
    );

    let current_depth = proj_coords.z - shadow_data.shadow_bias;

    // Bounds check
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return 1.0;  // Outside shadow map = lit
    }

    // PCF sampling with 5x5 kernel
    var shadow = 0.0;
    let texel_size = 1.0 / shadow_data.shadow_map_size;

    for (var x = -2; x <= 2; x++) {
        for (var y = -2; y <= 2; y++) {
            let offset = vec2(f32(x), f32(y)) * texel_size;
            shadow += textureSampleCompare(
                shadow_texture,
                shadow_sampler,
                uv + offset,
                current_depth
            );
        }
    }

    return shadow / 25.0;  // Average of 25 samples
}
```

## Quality Levels

| Quality | Kernel | Samples | Performance | Edge Quality |
|---------|--------|---------|-------------|--------------|
| Hard | 1×1 | 1 | Fastest | Aliased |
| Low | 3×3 | 9 | Fast | Slightly soft |
| Medium | 5×5 | 25 | Balanced | Soft |
| High | 7×7 | 49 | Slower | Very soft |

### Configuration

```rust
use vibe_renderer::{ShadowSettings, ShadowQuality};

let shadows = ShadowSettings {
    enabled: true,
    map_size: 2048,                    // Resolution
    quality: ShadowQuality::Medium,    // PCF kernel size
    bias: 0.005,                       // Depth bias
    normal_bias: 0.02,                 // Normal-based bias
    cascade_count: 4,                  // CSM cascades
};
```

## Shadow Bias

Shadow bias prevents "shadow acne" (self-shadowing artifacts):

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                           Shadow Acne Problem                                │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Without Bias:                     With Bias:                               │
│  ┌───────────────────┐             ┌───────────────────┐                    │
│  │ ▓▓░░▓▓░░▓▓░░▓▓░░ │             │ ░░░░░░░░░░░░░░░░ │                    │
│  │ ░░▓▓░░▓▓░░▓▓░░▓▓ │             │ ░░░░░░░░░░░░░░░░ │                    │
│  │ ▓▓░░▓▓░░▓▓░░▓▓░░ │             │ ░░░░░░░░░░░░░░░░ │                    │
│  │ Striped artifacts │             │ Clean surface     │                    │
│  └───────────────────┘             └───────────────────┘                    │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Bias Types

1. **Constant Bias**: Fixed offset added to depth
   ```wgsl
   let current_depth = proj_coords.z - constant_bias;
   ```

2. **Slope-Scale Bias**: Varies with surface angle
   ```wgsl
   let slope = max(abs(dFdx(depth)), abs(dFdy(depth)));
   let bias = constant_bias + slope_bias * slope;
   ```

3. **Normal Bias**: Offset along surface normal
   ```wgsl
   let offset_pos = world_pos + normal * normal_bias;
   ```

### Bias Trade-offs

| Too Little Bias | Too Much Bias |
|----------------|---------------|
| Shadow acne (stripes) | Peter panning (shadows detached) |
| Self-shadowing | Light leaking at edges |

Recommended starting values:
- Constant bias: 0.005
- Normal bias: 0.02

## Cascaded Shadow Maps (CSM)

For large outdoor scenes, a single shadow map doesn't provide enough resolution. CSM uses multiple shadow maps at different distances:

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                     Cascaded Shadow Maps                                     │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Camera ◉────────▶                                                         │
│                                                                             │
│         ┌────────┬────────────┬──────────────────┬─────────────────────┐   │
│         │Cascade │  Cascade   │    Cascade       │      Cascade        │   │
│         │   0    │     1      │       2          │         3           │   │
│         │ Near   │   Medium   │      Far         │     Very Far        │   │
│         │ High   │   Medium   │      Low         │     Lowest          │   │
│         │ Detail │   Detail   │     Detail       │      Detail         │   │
│         └────────┴────────────┴──────────────────┴─────────────────────┘   │
│                                                                             │
│  Distance:  0-10m    10-30m       30-100m           100-500m               │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Cascade Selection

```wgsl
fn get_cascade_index(view_depth: f32) -> u32 {
    for (var i = 0u; i < CASCADE_COUNT; i++) {
        if (view_depth < cascade_splits[i]) {
            return i;
        }
    }
    return CASCADE_COUNT - 1u;
}
```

### Cascade Blending

To avoid hard transitions between cascades:

```wgsl
fn sample_shadow_cascaded(world_pos: vec3<f32>, view_depth: f32) -> f32 {
    let cascade = get_cascade_index(view_depth);

    // Check if near cascade boundary
    let blend_distance = cascade_splits[cascade] * 0.1;
    let distance_to_split = cascade_splits[cascade] - view_depth;

    if (distance_to_split < blend_distance && cascade < CASCADE_COUNT - 1u) {
        // Blend between cascades
        let shadow_current = sample_cascade(world_pos, cascade);
        let shadow_next = sample_cascade(world_pos, cascade + 1u);
        let blend = distance_to_split / blend_distance;
        return mix(shadow_next, shadow_current, blend);
    }

    return sample_cascade(world_pos, cascade);
}
```

## Shadow Map Settings

### Resolution Recommendations

| Scene Size | Resolution | Memory |
|------------|------------|--------|
| Small indoor | 1024×1024 | 4 MB |
| Medium | 2048×2048 | 16 MB |
| Large outdoor | 4096×4096 | 64 MB |
| Ultra (CSM×4) | 2048×2048×4 | 64 MB |

### Depth Format

Vibe uses `Depth32Float` for maximum precision:

```rust
let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
    label: Some("Shadow Map"),
    size: wgpu::Extent3d {
        width: shadow_map_size,
        height: shadow_map_size,
        depth_or_array_layers: 1,
    },
    format: wgpu::TextureFormat::Depth32Float,
    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
         | wgpu::TextureUsages::TEXTURE_BINDING,
    // ...
});
```

## Integration with PBR

In the PBR shader, shadows modulate the direct lighting:

```wgsl
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // ... material setup ...

    // Sample shadow (only for primary directional light)
    let shadow_factor = sample_shadow_pcf(in.world_position);

    // Calculate direct lighting with shadow
    var Lo = vec3(0.0);

    // Directional lights
    for (var i = 0u; i < num_directional_lights; i++) {
        var contribution = calculate_brdf(N, V, L, radiance, ...);

        // Apply shadow to first light only
        if (i == 0u) {
            contribution *= shadow_factor;
        }

        Lo += contribution;
    }

    // IBL (ambient) is NOT affected by shadows
    let ibl = sample_environment_specular(...) + sample_environment_diffuse(...);

    return vec4(Lo + ibl + emissive, 1.0);
}
```

## Performance Tips

1. **Cull shadow casters** - Only render objects that cast shadows
2. **Use appropriate resolution** - Higher isn't always better
3. **Adjust bias per scene** - Fine-tune to eliminate artifacts
4. **Consider CSM for outdoor** - Better quality distribution
5. **Front-face culling** - Reduces shadow acne for closed meshes

## Debug Visualization

Enable shadow map debug view:

```rust
// In debug mode, render shadow map to screen
render_state.debug_shadow_map = true;
```

This displays the shadow depth texture to help diagnose issues.
