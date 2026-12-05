# Technical Specifications

## Scope

Vibe is a 3D game engine written in Rust, with an entity component system at its centre, a `wgpu` renderer and a native scene editor.

Not in scope today: networking, skeletal animation, a scripting language, ray tracing and global illumination.

## Technology

| Part | Library | Version |
|---|---|---|
| Language | Rust | current stable |
| Entity component system | `bevy_ecs` | 0.15 |
| Graphics | `wgpu` | 30 |
| Windowing | `winit` | 0.30 |
| Math | `glam` | 0.30 |
| Physics | `rapier3d` | 0.31 |
| Models | `gltf` | 1.4 |
| Images | `image` | 0.25 |
| UI layout | `taffy` | 0.9 |
| UI text | `glyphon` | 0.12 |
| Editor interface (in migration, see [the editor overview](../editor/overview.md)) | `egui`, `egui_tiles` | 0.38, 0.19 |
| Serialization | `serde`, `serde_json` | 1.0 |

Only the crate `bevy_ecs` is used. The app loop, the renderer and everything else are the engine's own.

## Crates

| Crate | Role | Depends on |
|---|---|---|
| `vibe-input` | Keyboard, mouse and touch state | |
| `vibe-core` | App loop, plugins, time, transforms, hierarchy, window | `vibe-input` |
| `vibe-renderer` | Renderer, lights, materials, meshes | `vibe-core` |
| `vibe-physics` | Rapier integration | `vibe-core` |
| `vibe-scene` | Scene documents, the entity builder, spawning | `vibe-core`, `vibe-renderer` |
| `vibe-assets` | Texture and glTF loading, asset identifiers, asset packs | |
| `vibe-audio` | Placeholder; no audio is implemented | |
| `vibe-ui` | Retained-mode UI framework; the debug overlay uses its text drawing | |
| `vibe-engine` | The crate games depend on: `Game`, the prelude, the link between ECS and renderer | all of the above |
| `vibe-editor` | Scene editor (binary), built on egui | `vibe-core`, `vibe-renderer`, `vibe-scene`, `vibe-assets` |

See the [architecture overview](../architecture/overview.md) for how they work together.

## Platforms

| Platform | State |
|---|---|
| Linux | Developed and tested here. CI builds and runs the tests, including rendering tests on a software driver |
| Windows, macOS | Expected to work through `wgpu` and `winit`; not built or tested by CI |
| Web | Not supported. No part of the engine is built for WebAssembly |
| iOS, Android | Not supported |

## Performance

No performance targets are set and nothing measures frame time yet. The `stress-test` example exists for manual checks.
