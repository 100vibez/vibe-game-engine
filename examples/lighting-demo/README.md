# Lighting Demo

Demonstrates the Vibe Engine's physically-based rendering (PBR) lighting system with various material types and multiple light sources.

## Running

```bash
cargo run -p lighting-demo
```

## Features Demonstrated

### PBR Materials

The demo showcases 8 spheres with different material properties:

**Front Row:**
- **Red Metallic** - metallic=1.0, roughness=0.3
- **Blue Rough** - metallic=0.0, roughness=0.9 (diffuse, matte)
- **Gold Metallic** - metallic=1.0, roughness=0.1 (shiny metal)
- **Green Emissive** - Self-illuminating with emissive glow
- **White Plastic** - metallic=0.0, roughness=0.5

**Back Row:**
- **Copper** - metallic=1.0, roughness=0.4
- **Brushed Aluminum** - metallic=1.0, roughness=0.6
- **Purple Rubber** - metallic=0.0, roughness=1.0 (very matte)

### Light Types

| Light Type | Color | Description |
|------------|-------|-------------|
| DirectionalLight | Warm white | Sun-like illumination from above |
| PointLight (Red) | Red | Left side, range 8 units |
| PointLight (Blue) | Blue | Right side, range 8 units |
| PointLight (White) | White | Center-back, range 10 units |
| SpotLight | Warm | Pointing at center, 22.5° cone |
| AmbientLight | Blue tint | Global fill lighting |

## What to Look For

1. **Metallic vs Non-metallic**: Compare the red metallic sphere (reflective) with the blue rough sphere (diffuse)
2. **Roughness**: Compare gold (smooth, mirror-like) with purple rubber (very matte)
3. **Emissive**: The green sphere glows independently of scene lighting
4. **Color Bleeding**: Notice how colored point lights affect nearby surfaces
5. **Specular Highlights**: Visible on smoother materials (gold, copper)

## Code Example

```rust
use vibe_engine::prelude::*;

// Create a metallic gold material
let gold = Material {
    base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
    metallic: 1.0,
    roughness: 0.1,
    ..Default::default()
};

// Create an emissive material
let emissive = Material {
    base_color: Vec4::new(0.1, 0.4, 0.1, 1.0),
    emissive: Vec3::new(0.2, 1.0, 0.3),
    emissive_intensity: 2.0,
    ..Default::default()
};

// Set up multiple light types
let sun = DirectionalLight::new(direction, color).with_intensity(1.2);
let point = PointLight::new(color, range).with_intensity(1.5);
let spot = SpotLight::new(direction, color, range, angle).with_intensity(2.0);
let ambient = AmbientLight::new(color, intensity);
```
