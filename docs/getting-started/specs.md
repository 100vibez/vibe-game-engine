# Technical Specifications

## Scope

Vibe is a game engine for 3D and 2D games, written in Rust, with an entity component system at its centre, a `wgpu` renderer and a native scene editor.

Not in scope today: networking, skeletal animation and a scripting language. Indirect light is computed with rays in compute shaders, off by default (see the [rendering guide](../rendering/overview.md)).

## Technology

| Part | Library | Version |
|---|---|---|
| Language | Rust | current stable |
| Entity component system | A library, private to `vibe-ecs` (ADR-0012) | 0.20 |
| Graphics | `wgpu` | 31 |
| Windowing | `winit` | 0.30 |
| Math | `glam` | 0.33 |
| Physics | `rapier3d`, `rapier2d` | 0.36 |
| Models | `gltf` | 1.4 |
| Images | `image` | 0.25 |
| Text layout | `cosmic-text` | 0.19 |
| Sound | `rodio`, with `lewton` and `hound` | 0.23 |
| Editor interface | `egui`, `egui_tiles` | 0.38, 0.19 |
| Serialization | `serde`, `serde_json` | 1.0 |

Of the project that the ECS library belongs to, only that one crate is used. The app loop, the renderer and everything else are the engine's own.

## Crates

| Crate | Role | Depends on |
|---|---|---|
| `vibe-ecs` | The ECS, and the border to the ECS library: the only crate that depends on it | |
| `vibe-core` | App loop, plugins, phases of the frame, time, transforms, hierarchy, window; shows the ECS as `vibe_core::ecs` | `vibe-ecs` |
| `vibe-input` | Keyboard, mouse and touch state, written by `InputPlugin` from the reports of the window | `vibe-core` |
| `vibe-renderer` | Renderer, lights, materials, meshes, drawing of text | `vibe-core`, `vibe-text` |
| `vibe-physics` | Rapier integration, 3D | `vibe-core` |
| `vibe-physics-2d` | Rapier integration, 2D, from the same source | `vibe-core` |
| `vibe-scene` | Scene documents, the entity builder, spawning | `vibe-core`, `vibe-renderer` |
| `vibe-assets` | Texture and glTF loading, asset identifiers, asset packs | `vibe-core` |
| `vibe-audio` | Sounds and music, volumes, sound placed in the world | `vibe-core`, `vibe-assets` |
| `vibe-text` | Fonts and text layout, without the GPU | |
| `vibe-engine` | The crate games depend on: `Game`, the prelude, the link between ECS and renderer | all of the above |
| `vibe-editor` | Scene editor (binary), built on egui | `vibe-core`, `vibe-engine`, `vibe-renderer`, `vibe-scene`, `vibe-assets`, `vibe-physics`, `vibe-text` |

Two tools are part of the workspace too: `tools/benchmark` (`vibe-benchmark`) measures the time of frames, and `tools/reference` (`vibe-reference`) compares pictures with a path tracer. Both depend on `vibe-engine`.

See the [architecture overview](../architecture/overview.md) for how they work together.

## Platforms

| Platform | State |
|---|---|
| Linux | Developed here. CI builds and runs the tests, including rendering tests on a software driver. The renderer is measured on an NVIDIA RTX 2080 Super with Vulkan |
| macOS | Developed here. The renderer is measured on an Apple M5 with Metal; not built or tested by CI |
| Windows | Expected to work through `wgpu` and `winit`; not built, tested or measured |
| Web | Not supported. No part of the engine is built for WebAssembly |
| iOS, Android | Not supported |

## Performance

`vibe-benchmark` measures the time of frames on generated scenes and on Intel Sponza, along a fixed camera path ([REQ-RND-015](../requirements/rendering/REQ-RND-015.md)). Limits of time are set per technique in the rendering requirements. The `stress-test` example exists for manual checks.
