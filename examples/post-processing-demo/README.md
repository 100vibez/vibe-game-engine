# Post-Processing Demo

Demonstrates HDR rendering, bloom, tonemapping, and FXAA post-processing effects in the Vibe engine.

## Features Demonstrated

- **HDR Rendering** - High dynamic range with Rgba16Float render target
- **Bloom** - Glowing emissive objects with light bleeding effect
- **Tonemapping** - ACES filmic conversion from HDR to display range
- **FXAA** - Fast approximate anti-aliasing for smoother edges

## Scene Layout

```
                Back Wall (z=-4)
                    |
    Side Wall ------+
        |
    [Boxes]     [Emissive Spheres]     [Contrast Pillars]
                  Red  Cyan                ||||
                   White-Hot

    Camera at (6, 4, 6) looking at (0, 1, 0)
```

## Test Elements

| Element | Purpose |
|---------|---------|
| Red Glow Sphere | Bloom test - emissive 5.0 @ 3x intensity |
| Cyan Glow Sphere | Bloom test - emissive 4.5 @ 2.5x intensity |
| White Hot Sphere | HDR clipping test - emissive 10.0 @ 5x intensity |
| Corner Walls | SSAO test - ambient occlusion in corners |
| Stacked Boxes | SSAO test - contact shadows and crevices |
| B/W Pillars | FXAA test - high contrast edge aliasing |

## Lighting

- Bright warm point light (15 range, 3x intensity)
- Red accent light (8 range, 2x intensity)
- Blue accent light (8 range, 2x intensity)
- Warm spotlight pointing down (30° cone, 2.5x intensity)
- Low ambient (0.2 intensity) to let effects stand out

## Running

```bash
cargo run -p post-processing-demo
```

## Notes

- SSAO darkens the corners between the walls and the stacked boxes
- Bloom threshold is set to 1.0 - only pixels brighter than 1.0 bloom
- Bloom strength is fixed at 0.04 of the bright areas' light
- FXAA uses medium quality preset by default
