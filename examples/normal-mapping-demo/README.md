# Normal Mapping Demo

Demonstrates normal mapping for adding surface detail without extra geometry using the Vibe engine's PBR rendering system.

## Features Demonstrated

- **Texture loading** from file paths (PNG format)
- **Normal mapping** for surface detail (bumps, cracks, wood grain)
- **Side-by-side comparison** of flat vs normal-mapped surfaces
- **Multiple texture types**: rock and wood materials
- **Normal scale parameter** to control effect intensity

## Scene Layout

```
                    Back Wall (z=-3)
    [Rock Wall]      [Wood Panel]      [Tile]
    normal=1.5x      normal=1.0x

    [Metal]  [Metal]           [Rough]  [Rough]
     flat    detail             flat    detail

    [Flat Rock]              [Normal-Mapped Rock]
    (color only)             (color + normal map)

    [Spheres with varying normal_scale 0.0 - 2.0]

    Camera at (0, 3, 6) looking at (0, 1, 0)
```

## Textures Used

| Texture | File | Purpose |
|---------|------|---------|
| Rock Color | `assets/textures/Rock051_1K-PNG_Color.png` | Base color/albedo |
| Rock Normal | `assets/textures/Rock051_1K-PNG_NormalGL.png` | Surface detail |
| Wood Color | `assets/textures/Wood051_1K-PNG_Color.png` | Base color/albedo |
| Wood Normal | `assets/textures/Wood051_1K-PNG_NormalGL.png` | Wood grain detail |

## How Normal Mapping Works

Normal maps encode surface direction information in RGB values:
- **R** = X direction (left/right tilt)
- **G** = Y direction (up/down tilt)
- **B** = Z direction (surface facing)

The shader perturbs lighting calculations using this data, creating the illusion of detailed geometry on flat surfaces.

## Normal Scale Values

| Value | Effect |
|-------|--------|
| 0.0 | Flat (normal map disabled) |
| 0.5 | Subtle detail |
| 1.0 | Standard/full effect |
| 1.5+ | Exaggerated detail |

## Running

```bash
cargo run -p normal-mapping-demo
```

## Code Example

```rust
// Material with normal map
Material {
    base_color: Vec4::new(1.0, 1.0, 1.0, 1.0),
    roughness: 0.8,
    normal_scale: 1.0,
    base_color_texture: Some("assets/textures/Rock051_1K-PNG_Color.png".to_string()),
    normal_texture: Some("assets/textures/Rock051_1K-PNG_NormalGL.png".to_string()),
    ..Default::default()
}
```

## Notes

- Uses OpenGL-format normal maps (Y+ up) - files ending in `_NormalGL.png`
- DirectX-format normal maps would need Y channel inverted
- Textures are cached after first load for performance
