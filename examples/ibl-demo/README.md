# IBL Demo

Demonstrates Image-Based Lighting (IBL) and environment mapping for physically-based rendering.

## Features Demonstrated

- **Procedural Skybox** - Environment providing ambient lighting
- **Roughness Variation** - Mirror-smooth to matte surfaces
- **Metallic Variation** - Dielectric to fully metallic materials
- **Colored Metals** - Gold, copper, and chrome materials
- **Environment Reflections** - Skybox reflected on metallic surfaces

## Scene Layout

### Front Row (Roughness Comparison)
5 silver metallic spheres with varying roughness:

| Sphere | Roughness | Appearance |
|--------|-----------|------------|
| 1 | 0.0 | Perfect mirror |
| 2 | 0.25 | Glossy |
| 3 | 0.5 | Semi-glossy |
| 4 | 0.75 | Satin |
| 5 | 1.0 | Matte |

### Back Row (Metallic Comparison)
5 red spheres with varying metallic values (roughness=0.3):

| Sphere | Metallic | Appearance |
|--------|----------|------------|
| 1 | 0.0 | Plastic/dielectric |
| 2 | 0.25 | Slightly metallic |
| 3 | 0.5 | Half metallic |
| 4 | 0.75 | Mostly metallic |
| 5 | 1.0 | Fully metallic |

### Special Spheres

| Sphere | Position | Material |
|--------|----------|----------|
| Gold | Left side | Gold color, metallic=1.0, roughness=0.1 |
| Copper | Right side | Copper color, metallic=1.0, roughness=0.2 |
| Chrome | Center elevated | Silver, metallic=1.0, roughness=0.0 (perfect mirror) |

## Running

```bash
cargo run -p ibl-demo
```

## Technical Details

### PBR Material Properties

- **Base Color**: The albedo/diffuse color of the material
- **Metallic**: 0.0 = dielectric (plastic), 1.0 = metal
- **Roughness**: 0.0 = mirror smooth, 1.0 = completely rough

### How IBL Works

1. Skybox provides environment lighting
2. Metallic surfaces reflect the environment based on roughness
3. Dielectric surfaces show diffuse lighting with subtle reflections
4. Roughness blurs the reflected environment image

## Notes

- Chrome sphere shows sharpest environment reflection (roughness=0)
- Red spheres in back row demonstrate how metallic affects color appearance
- Gold and copper show how base_color tints metallic reflections
