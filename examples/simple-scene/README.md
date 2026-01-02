# Simple Scene

Minimal "hello world" example demonstrating the high-level Vibe API.

## Features Demonstrated

- **SceneDocument** - Programmatic scene creation
- **EntityBuilder** - Fluent API for spawning entities
- **Game Builder** - Automatic rendering setup
- **Basic Primitives** - Cubes, spheres, and planes

## Scene Contents

```
        [Yellow Cube]     y=2
             |
    [Blue]  [Red]  [Green]    y=0.5
     Cube   Cube   Sphere
       |      |      |
    ═══════════════════════   Ground plane

    Camera at (0, 3, 6) looking at origin
```

| Entity | Type | Position | Color |
|--------|------|----------|-------|
| Camera | Camera | (0, 3, 6) | - |
| Red Cube | Cube | (0, 0.5, 0) | Red |
| Green Sphere | Sphere | (2, 0.5, 0) | Green |
| Blue Cube | Cube | (-2, 0.5, 0) | Blue |
| Yellow Cube | Cube | (0, 2, 0) | Yellow |
| Ground | Plane | (0, 0, 0) | Gray |

## Code Highlights

```rust
// Create scene with fluent API
let scene = SceneDocument::new("Demo Scene");

scene.spawn_cube()
    .position(0.0, 0.5, 0.0)
    .color(Color::RED)
    .build();

// Run with automatic rendering
Game::new()
    .scene_document(scene)
    .run();
```

## Running

```bash
cargo run -p simple-scene
```

## Notes

- This is the recommended starting point for new users
- Shows the modern SceneDocument/Game builder approach
- No manual pipeline setup required
- 6 total entities including camera
