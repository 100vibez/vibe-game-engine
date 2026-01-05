# Vibe Engine Architecture Overview

Vibe is a Rust-based 3D game engine targeting WebGPU with cross-platform support for desktop, web, and mobile platforms.

## Design Principles

1. **Modular Architecture** - Each subsystem is a separate crate
2. **ECS-First** - Entity Component System using `bevy_ecs`
3. **WebGPU Native** - Modern graphics API with web compatibility
4. **Serialization Ready** - All components support JSON serialization
5. **Editor Integration** - Built with visual editing in mind

## High-Level Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      vibe-engine                            │
│                   (umbrella crate)                          │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐         │
│  │ vibe-scene  │  │vibe-renderer│  │ vibe-input  │         │
│  │   (JSON)    │  │  (WebGPU)   │  │ (keyboard,  │         │
│  │             │  │             │  │  mouse)     │         │
│  └──────┬──────┘  └──────┬──────┘  └──────┬──────┘         │
│         │                │                │                 │
│  ┌──────┴────────────────┴────────────────┴──────┐         │
│  │                  vibe-core                     │         │
│  │     (ECS, game loop, transforms, time)        │         │
│  └───────────────────────────────────────────────┘         │
│                                                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐         │
│  │vibe-physics │  │ vibe-audio  │  │ vibe-assets │         │
│  │ (Rapier3D)  │  │  (rodio)    │  │ (GLTF, PNG) │         │
│  └─────────────┘  └─────────────┘  └─────────────┘         │
│                                                             │
│  ┌───────────────────────────────────────────────┐         │
│  │                  vibe-ui                       │         │
│  │     (immediate-mode UI for editor)            │         │
│  └───────────────────────────────────────────────┘         │
│                                                             │
└─────────────────────────────────────────────────────────────┘
                            │
                            ▼
              ┌─────────────────────────┐
              │      vibe-editor        │
              │  (native desktop app)   │
              └─────────────────────────┘
```

## Crate Dependencies

```
vibe-engine (umbrella)
├── vibe-core       (foundation - ECS, transforms, time)
├── vibe-renderer   (WebGPU rendering, PBR, post-processing)
├── vibe-input      (keyboard, mouse, touch input)
├── vibe-physics    (Rapier3D integration)
├── vibe-audio      (sound playback)
├── vibe-assets     (GLTF loading, textures)
├── vibe-scene      (scene serialization, spawner)
└── vibe-ui         (immediate-mode UI framework)

vibe-editor (standalone application)
└── Uses: vibe-engine, vibe-ui
```

## Core Subsystems

### Game Loop

The engine uses a `RedrawRequested`-based game loop via `winit`:

```
┌─────────────────────────────────────────┐
│              Main Loop                   │
├─────────────────────────────────────────┤
│  1. Process Window Events               │
│  2. Update Input State                  │
│  3. Update Time Resource                │
│  4. Run ECS Systems                     │
│     - Update Stage                      │
│     - PreRender Stage                   │
│     - Render Stage                      │
│     - PostRender Stage                  │
│  5. Present Frame                       │
└─────────────────────────────────────────┘
```

### Entity Component System

Vibe uses `bevy_ecs` for its ECS implementation:

- **Entities** - Unique identifiers for game objects
- **Components** - Data attached to entities (Transform, Mesh, etc.)
- **Resources** - Global singleton data (Time, Input, etc.)
- **Systems** - Functions that operate on queries of components

### Rendering Pipeline

WebGPU-based forward rendering:

```
┌─────────────┐    ┌─────────────┐    ┌─────────────┐
│   Meshes    │ -> │  Pipeline   │ -> │   Output    │
│  Materials  │    │  Shaders    │    │   Surface   │
│   Camera    │    │  Uniforms   │    │             │
└─────────────┘    └─────────────┘    └─────────────┘
```

### Scene Format

JSON-based scene serialization for editor integration:

```json
{
  "name": "Level 1",
  "entities": [
    {
      "id": "uuid-here",
      "name": "Player",
      "transform": { "position": [0, 1, 0] },
      "components": {
        "Camera": { "fov": 60 },
        "Mesh": { "source": { "Primitive": "Cube" } }
      }
    }
  ]
}
```

## Platform Support

| Platform | Status | Backend |
|----------|--------|---------|
| Windows | Supported | DirectX 12 via WebGPU |
| macOS | Supported | Metal via WebGPU |
| Linux | Supported | Vulkan via WebGPU |
| Web | Planned | WebGPU/WebGL2 |
| iOS | Planned | Metal via WebGPU |
| Android | Planned | Vulkan via WebGPU |

## Memory Management

- **GPU Resources** - Managed by `wgpu` with automatic cleanup
- **Asset Handles** - Reference-counted handles for loaded assets
- **ECS Storage** - Archetypal storage via `bevy_ecs`

## Threading Model

Currently single-threaded with planned parallelism:

- Main thread: Window events, ECS, rendering
- Future: Parallel system execution, async asset loading
