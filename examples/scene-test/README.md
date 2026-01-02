# Scene Serialization Test

Comprehensive test of the SceneDocument API demonstrating all scene serialization features.

## Features Tested

- **Camera Setup** - Perspective and orthographic projections
- **Entity Hierarchy** - Parent/child relationships, nested grandchildren
- **Mesh Primitives** - Cube, sphere, plane, cylinder, capsule
- **PBR Materials** - Metallic, roughness, emissive, transparent, textured
- **Light Types** - Directional, point, spot, ambient
- **Physics Components** - Dynamic, static, kinematic rigid bodies with colliders
- **Tags & Custom Components** - Entity tagging and custom serializable data
- **JSON Serialization** - Round-trip serialize/deserialize validation

## Scene Layout

```
    Background (z=-5): Physics test area
    - Dynamic box, sphere, capsule, cylinder
    - Static platform
    - Kinematic mover

    Middle Row (z=0): Material tests
    - Full PBR, Polished metal, Matte plastic
    - Emissive glow, Transparent, Textured

    Front Row (z=3): Mesh primitives
    - Cube, Sphere, Cylinder, Capsule
    - Rotated cube, Non-uniform scaled cube

    Left (x=-5): Hierarchy test
    - Parent cube with child sphere and cube
    - Grandchild nested under child

    Right (z=-3): Tags and custom components
    - Tagged entities, Custom Health/Inventory components

    Camera at (0, 5, 12) looking at origin
```

## Material Tests

| Material | Properties |
|----------|------------|
| Full PBR | metallic=0.8, roughness=0.2, emissive |
| Polished Metal | metallic=1.0, roughness=0.05 |
| Matte Plastic | metallic=0.0, roughness=1.0 |
| Emissive Glow | Green glow, intensity=3.0 |
| Transparent | alpha=0.5 |
| Textured | Texture path references |

## Physics Tests

| Entity | Body Type | Collider |
|--------|-----------|----------|
| Dynamic Box | Dynamic | Box |
| Dynamic Sphere | Dynamic | Sphere |
| Static Platform | Static | Box |
| Kinematic Mover | KinematicPositionBased | Box |
| Capsule Test | Dynamic | Capsule |
| Cylinder Test | Dynamic | Cylinder |

## Running

```bash
cargo run -p scene-test
```

## Console Output

The demo outputs serialization statistics:
- JSON byte size (pretty and compact)
- Entity and component counts
- Round-trip validation results
- Sample JSON preview

## Notes

- Tests JSON round-trip: serialize → deserialize → verify
- Validates all component types serialize correctly
- Custom components use serde derive for serialization
- Physics objects will fall and interact when scene runs
