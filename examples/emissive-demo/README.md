# Emissive Demo

Demonstrates emissive materials with various intensities and colors using the Vibe engine's PBR rendering system.

## Features Demonstrated

- **Emissive materials** with intensity values from 1x to 15x
- **Neon sign effects** spelling "VIBE" on back wall
- **Glowing orbs** showing intensity progression (1x, 2x, 4x, 6x, 8x, 10x)
- **Light bulb simulation** with warm white emissive spheres
- **Lava pool** with orange/red emissive plane
- **Energy core** with containment rings at 15x intensity
- **Rainbow spectrum** of 8 colored emissive spheres
- **Contrast objects** (chrome, white diffuse, matte black) to show emissive vs non-emissive

## Scene Layout

```
                    Back Wall (z=-6)
    V  I  B  E     (Neon signs at y=4)

    [Energy Core]        [White]    [Lava Pool]
        with rings       [Chrome]   with border

    [Orbs 1x-10x] ......................... (z=2)

    [Rainbow Spectrum] .................... (z=5)

    Camera at (0, 6, 14) looking at (0, 1.5, 0)
```

## Emissive Intensity Reference

| Object | Intensity | Purpose |
|--------|-----------|---------|
| Subtle Glow | 1x | Minimum visible glow |
| Rainbow Spheres | 3x | Standard glow |
| Neon Signs | 4x | Bright signage |
| Light Bulbs | 8x | Light source simulation |
| Intense Bloom | 10x | Strong bloom test |
| Energy Core | 15x | Maximum bloom test |

## Running

```bash
cargo run -p emissive-demo
```

## Notes

- Scene uses minimal ambient light (0.1 intensity) to make emissive objects stand out
- Dark ground and back wall provide contrast for bloom effects
- Without bloom post-processing, emissive appears as bright colors (tonemapped)
- With bloom post-processing enabled, high-intensity emissives produce visible glow halos
