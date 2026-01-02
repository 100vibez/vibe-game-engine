# Material Showcase

Demonstrates the Vibe Engine's Physically Based Rendering (PBR) material system with a gallery of materials.

## Running

```bash
cargo run -p material-showcase
```

## Scene Layout

The scene is arranged in rows from back to front:

### 1. Metallic/Roughness Matrix (Back)
A 7x7 grid of spheres demonstrating the interaction between metallic (0-1) and roughness (0-1) parameters.

### 2. Real-World Metals (Middle)
7 spheres: Gold, Silver, Copper, Iron, Aluminum, Titanium, Chrome

### 3. Dielectric Materials (Front)
7 non-metallic spheres: Red Plastic, Blue Rubber, Green Ceramic, White Porcelain, Wood, Concrete, Glass

### 4. Emissive Materials
5 self-illuminating spheres (if visible): Lava, Neon Green, Electric Blue, Hot Pink, Sun Yellow

## Lighting

- Main directional light (warm sunlight)
- Fill directional light (cool)
- Ambient light (blue-tinted)

## Code Example

```rust
use vibe_engine::prelude::*;

// Realistic gold material
let gold = Material {
    base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
    metallic: 1.0,
    roughness: 0.1,
    ..Default::default()
};

// Emissive neon material
let neon = Material {
    base_color: Vec4::new(0.1, 0.1, 0.1, 1.0),
    emissive: Vec3::new(0.3, 3.0, 0.3),
    emissive_intensity: 2.0,
    ..Default::default()
};
```

## Known Issues

- Metallic/roughness variations in the matrix may appear subtle
- Emissive materials may not show visible glow (emissive rendering WIP)
