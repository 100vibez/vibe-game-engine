# Vibe Game Engine - Technical Specification

## Overview

**Vibe** is a 3D game engine written in Rust, designed for cross-platform deployment including desktop, web browsers, and mobile devices. The engine uses a modern Entity-Component-System (ECS) architecture and targets the WebGPU graphics API.

## Design Goals

- **Cross-platform**: Windows, macOS, Linux, Web (WASM), iOS, Android
- **Modern Architecture**: ECS-based design using `bevy_ecs`
- **WebGPU-First**: Modern GPU capabilities via `wgpu`
- **Developer-Friendly**: Clean, ergonomic API
- **Visual Editor**: Native scene editor with real-time preview

## Non-Goals (Current Scope)

- Networking / multiplayer
- Global illumination / ray tracing
- Skeletal animation
- Scripting language integration

## Technology Stack

| Component | Technology | Version |
|-----------|------------|---------|
| Language | Rust | 1.75+ |
| Graphics | wgpu | 28 |
| ECS | bevy_ecs | 0.15 |
| Math | glam | 0.29 |
| Windowing | winit | 0.30 |
| Physics | rapier3d | 0.29 |
| UI Layout | taffy | 0.6 |
| Text | glyphon | git main |
| Assets | gltf | 1.4 |
| Images | image | 0.25 |
| Serialization | serde | 1.0 |
| Async | tokio | 1.x |

## Crate Structure

```
crates/
├── vibe-core       # ECS, game loop, transforms, hierarchy
├── vibe-renderer   # WebGPU rendering, PBR materials, lights
├── vibe-physics    # Rapier integration, colliders, rigidbodies
├── vibe-input      # Keyboard, mouse, touch, gamepad
├── vibe-audio      # Audio playback (placeholder)
├── vibe-assets     # Asset loading, GLTF, textures
├── vibe-scene      # Scene serialization, spawning
├── vibe-ui         # Native retained-mode GUI framework
├── vibe-editor     # Visual scene editor
└── vibe-engine     # Umbrella crate with prelude
```

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Game / Application                        │
├─────────────────────────────────────────────────────────────┤
│                     vibe-engine (umbrella)                   │
├──────────┬──────────┬──────────┬──────────┬────────────────┤
│ Renderer │  Physics │  Audio   │  Input   │     Assets     │
│  (PBR)   │ (Rapier) │          │          │   (GLTF/PNG)   │
├──────────┴──────────┴──────────┴──────────┴────────────────┤
│                     vibe-core (ECS)                          │
├─────────────────────────────────────────────────────────────┤
│                   Platform (winit, wgpu)                     │
└─────────────────────────────────────────────────────────────┘
```

## Detailed Documentation

Architecture documentation is in the `architecture/` directory:

| Document | Description |
|----------|-------------|
| [overview.md](architecture/overview.md) | High-level engine architecture |
| [ecs.md](architecture/ecs.md) | Entity Component System patterns |
| [rendering-pipeline.md](architecture/rendering-pipeline.md) | PBR rendering, lights, shadows |
| [physics.md](architecture/physics.md) | Rapier physics integration |
| [ui-system.md](architecture/ui-system.md) | vibe-ui framework design |
| [scene-format.md](architecture/scene-format.md) | JSON scene specification |
| [scene-driven-games.md](architecture/scene-driven-games.md) | High-level game API |

## Performance Targets

| Metric | Target |
|--------|--------|
| Frame Rate | 60 FPS desktop, 30 FPS minimum mobile |
| Draw Calls | < 100 per frame (typical scene) |
| Memory | < 200MB RAM |
| Load Time | < 3 seconds to gameplay |
| WASM Size | < 10MB (gzipped < 3MB) |

## Platform Support

### Desktop (Windows, macOS, Linux)
- Native compilation with `cargo build --release`
- wgpu uses Vulkan/Metal/DX12 backends
- Full feature support

### Web (WASM)
- `cargo build --target wasm32-unknown-unknown`
- WebGPU primary, WebGL2 fallback planned
- Some features may be limited

### Mobile (iOS, Android)
- WebView wrapper approach (Capacitor/Tauri Mobile)
- Touch input support
- Performance-adjusted settings

---

*For implementation status, see [../PROGRESS.md](../PROGRESS.md)*

*Last Updated: January 2026*
