# Multi-Light Demo

Comprehensive showcase of all light types working together in the Vibe engine's PBR lighting system.

## Features Demonstrated

- **Directional Lights** - Sun/moon simulation with shadow casting
- **Point Lights** - Omnidirectional colored lights (chandelier, accent lights)
- **Spot Lights** - Focused beams with inner/outer angle falloff
- **Ambient Light** - Global fill illumination
- **Light Color Mixing** - Multiple colored lights blending on surfaces
- **Shadow Mapping** - Real-time shadows from directional light

## Scene Layout

```
              [Back Walls]

    [Pillar]              [Pillar]
         * * * * * * *  (Chandelier)

    [Pillar]  [Statue]  [Pillar]
              (spheres)

    (Spot)              (Spot)

    [Colored Point Lights scattered throughout]

    Camera at (0, 6, 12) looking at (0, 1.5, 0)
```

## Light Configuration

### Directional Lights
- Primary sun light with shadows
- Secondary fill light (opposite direction)

### Point Lights
- **Chandelier**: Row of warm white lights at ceiling height
- **Colored accents**: Red, green, blue, yellow, cyan creating pools on ground

### Spot Lights
- Left and right stage spots pointing at central statue
- Visible inner/outer angle falloff

### Ambient Light
- Low intensity (0.08) warm tint for fill

## Materials in Scene

| Object | Material Type |
|--------|--------------|
| Ground | Dark matte (roughness 0.9) |
| Statue base | Dark matte |
| Statue top | Chrome metallic |
| Pillars | Light matte |
| Spheres | Various metallic/roughness |

## Running

```bash
cargo run -p multi-light-demo
```

## Notes

- Maximum 4 directional lights supported
- Point and spot lights limited by shader array size
- Shadow mapping only from primary directional light
- Low ambient allows colored lights to show clearly
