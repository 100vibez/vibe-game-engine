# Skybox Demo

Demonstrates skybox rendering with procedural sky generation and reflective materials.

## Features Demonstrated

- **Procedural Skybox** - Gradient sky with zenith/horizon colors and sun glow
- **Atmospheric Scattering** - Subtle orange tint near horizon
- **Reflective Metals** - Chrome, gold, and copper spheres
- **Roughness Comparison** - Row of spheres showing 0.0 to 1.0 roughness
- **Silhouettes** - Pillars creating dark shapes against the sky

## Scene Setup

- **Skybox**: Procedural gradient sky
  - Deep blue zenith (top of sky)
  - Light blue horizon
  - Brownish ground color below horizon
  - Subtle sun glow effect
- **Ground**: Reflective dark metallic surface
- **Spheres**: Central chrome (perfect mirror), gold, and copper
- **Roughness row**: 5 spheres with roughness 0.0, 0.25, 0.5, 0.75, 1.0
- **Pillars**: 4 tall pillars in a circle

## Running

```bash
cargo run -p skybox-demo
```

## Technical Details

### Procedural Sky Algorithm

1. Calculates world-space ray direction per pixel
2. Uses Y-component to determine sky vs ground
3. Blends colors based on elevation angle:
   - Above horizon: horizon → zenith gradient
   - Below horizon: horizon → ground gradient
4. Adds sun disk and atmospheric glow
5. Applies Reinhard tonemapping and gamma correction

### Rendering Order

1. Skybox pass (full-screen triangle, depth at far plane)
2. PBR geometry pass (loads previous color, renders in front)

## Notes

- Procedural skybox requires no texture assets
- Uses inverse view-projection matrix for ray generation
- Skybox rendered with `LessEqual` depth test, no depth write
