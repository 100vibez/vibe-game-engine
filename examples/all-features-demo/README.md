# All Features Demo

Comprehensive museum-style showcase demonstrating ALL rendering features of the Vibe engine.

## Features Demonstrated

- **PBR Materials** - Metallic/roughness variations, real-world metals, dielectrics
- **Multiple Light Types** - Directional (sun), point lights, spot lights, ambient
- **Shadows** - Directional light shadow mapping
- **Emissive/Bloom** - Self-illuminating materials with HDR bloom effects
- **Skybox** - Procedural sky providing environment reflections
- **Normal Mapping** - Surface detail through normal_scale variations
- **SSAO** - Screen-space ambient occlusion with corner/crevice geometry
- **FXAA** - Anti-aliasing test with high-contrast edges

## Scene Layout

```
                    Background: Reflective Spheres (z=-8 to -10)
                    5 chrome spheres (roughness 0.0-0.4) + 2 colored metals

    Left Area (-X)              Center                  Right Area (+X)
    Material Gallery         Central Sculpture         Architecture Exhibit
    - 5 Metals (Gold,        - Gold sphere             - Back wall + Side wall
      Silver, Copper,        - 4 Orbiting spheres      - Corner boxes (SSAO)
      Iron, Chrome)          - 4 Decorative cubes      - Wall pillars
    - 5 Dielectrics          - Large pedestal
      (Plastic, Rubber,
      Ceramic, Porcelain,
      Concrete)

                    Foreground: Emissive Sources (z=6-8)
                    Lava, Neon, Electric, Pink, Yellow + White Hot Core

    FXAA Test Zone (-5, 4)          Normal Mapping Exhibit (5, 5)
    - B/W contrast pillars          - 7 spheres (normal_scale 0.0-2.0)
    - Diagonal edge test            - 3 surface panels (Stone, Metal, Wood)

    Camera at (0, 6, 16) looking at (0, 2, 0)
```

## Material Gallery

| Material | Type | Metallic | Roughness |
|----------|------|----------|-----------|
| Gold | Metal | 1.0 | 0.1 |
| Silver | Metal | 1.0 | 0.15 |
| Copper | Metal | 1.0 | 0.2 |
| Iron | Metal | 1.0 | 0.4 |
| Chrome | Metal | 1.0 | 0.05 |
| Red Plastic | Dielectric | 0.0 | 0.4 |
| Blue Rubber | Dielectric | 0.0 | 0.9 |
| Ceramic | Dielectric | 0.0 | 0.2 |
| Porcelain | Dielectric | 0.0 | 0.1 |
| Concrete | Dielectric | 0.0 | 0.95 |

## Lighting Setup

| Light | Type | Color | Intensity | Purpose |
|-------|------|-------|-----------|---------|
| Sun | Directional | Warm white | 1.5x | Main light with shadows |
| Red Point | Point | Red | 1.5x | Material gallery accent |
| Blue Point | Point | Blue | 1.5x | Architecture accent |
| Green Point | Point | Green | 1.2x | Background reflections |
| Warm Point | Point | Warm white | 2.0x | Central sculpture |
| Sculpture Spot | Spot | Warm white | 2.5x | Sculpture highlight |
| Gallery Spot | Spot | Cool white | 2.0x | Gallery highlight |
| Ambient | Ambient | Blue tint | 0.3x | Fill light |

## Running

```bash
cargo run -p all-features-demo
```

## Notes

- Window size: 1600x900 for best viewing
- Scene contains 60+ entities
- Uses procedural skybox for environment reflections
- SSAO effect visible in wall corners and box contacts
- Bloom visible on emissive spheres in foreground
