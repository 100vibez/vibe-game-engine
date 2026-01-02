# Endless Runner

Basic demo showcasing textured rendering and keyboard input using the Vibe engine's low-level API.

## Features Demonstrated

- **Window Creation** - Custom window configuration with DefaultPlugins
- **Textured Rendering** - Wood texture loaded from file and applied to cube
- **Keyboard Input** - Real-time input handling for rotation control
- **Custom Render Pipeline** - Manual TexturedPipeline setup (legacy approach)
- **ECS Resources** - Custom resources for rotation state

## Controls

| Key | Action |
|-----|--------|
| `←` / `A` | Rotate counter-clockwise |
| `→` / `D` | Rotate clockwise |
| `Space` | Reset rotation |

## Scene

```
    Camera at (0, 2, 4) looking at origin
              ↓
         ┌─────────┐
         │  Wood   │  ← Textured cube
         │  Cube   │    (rotates on Y axis)
         └─────────┘

    Dark blue background (0.1, 0.1, 0.15)
```

## Technical Details

This example uses the **legacy manual rendering approach**:
- Creates `RenderContext` directly
- Sets up `TexturedPipeline` manually
- Uses custom render callback via `app.set_render_callback()`
- Manually manages camera/model uniform buffers

Modern examples should use `Game::new().scene_document()` instead.

## Required Assets

```
assets/textures/Wood051_1K-PNG_Color.png
```

## Running

```bash
cargo run -p endless-runner
```

## Notes

- Rotation speed: 180°/second (π radians/second)
- Angle automatically wraps at 360° (2π radians)
- This was the first example created during Phase 0/1
- Demonstrates the engine's low-level API for custom rendering
