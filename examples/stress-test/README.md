# Stress Test

Rendering performance benchmark testing the engine with many objects and lights.

## Test Parameters

| Category | Count | Details |
|----------|-------|---------|
| **Objects** | 400 | 20x20 grid of alternating cubes/spheres |
| **Point Lights** | 64 | 8x8 grid above the objects |
| **Spot Lights** | 16 | Circle around perimeter |
| **Directional Lights** | 4 | From different angles |
| **Ambient Light** | 1 | Fill light |
| **Total Entities** | ~486 | Objects + lights + ground + camera |

## Scene Layout

```
        [16 Spot Lights in circle at y=8, radius=20]
                          ↓
    ┌─────────────────────────────────────────┐
    │     [64 Point Lights grid at y=3]       │
    │                                         │
    │   ○ □ ○ □ ○ □ ○ □ ○ □ ○ □ ○ □ ○ □ ○ □ ○ □   │
    │   □ ○ □ ○ □ ○ □ ○ □ ○ □ ○ □ ○ □ ○ □ ○ □ ○   │
    │   ○ □ ○ □ ○ □ ○ □ ○ □ ... (20x20 grid)  │
    │                                         │
    └─────────────────────────────────────────┘
         Ground plane (50x50)

    Camera at (0, 15, 25) looking at origin
```

## Material Variations

Objects have varied PBR properties based on grid position:
- **Color**: Gradient from position (r=x, b=z)
- **Metallic**: Alternating rows (0.0 or 1.0)
- **Roughness**: Varies 0.0-0.9 based on position

## Light Colors

- **Point Lights**: Rainbow hue spectrum across grid
- **Spot Lights**: Rainbow hue around circle
- **Directional Lights**: Warm/cool white variations

## Performance Bottlenecks Tested

- Draw call overhead (400 individual objects)
- Light calculation (84 lights total)
- Material binding (varied materials per object)
- GPU vertex processing
- Fragment shader complexity (PBR with many lights)

## Running

```bash
cargo run -p stress-test
```

## Notes

- Performance will vary by GPU capability
- Useful for profiling renderer optimizations
- Can be modified to increase/decrease object count
- Watch for frame rate drops with many lights
