# Vibe Game Engine

Vibe is a 3D game engine written in Rust. It is built on `bevy_ecs` for the entity component system, `wgpu` for rendering, `winit` for windowing and Rapier for physics, and it comes with a native scene editor.

The engine is under development and has no release yet. It renders scenes with physically based lighting, shadows and post-processing, simulates rigid bodies with Rapier, loads scenes from JSON files, and reads keyboard, mouse and touch input. Several parts are incomplete: there is no audio, a game has no user interface, and the editor does not yet show scenes through the engine's renderer. Each section of this book says what works today and what does not.

## Where to start

| If you want to | Read |
|---|---|
| Run an example and write a first program | [Quick Start](getting-started/quick-start.md) |
| See what the engine can do today | [Features](getting-started/features.md) |
| Know the technology, the crates and the supported platforms | [Technical Specifications](getting-started/specs.md) |
| Use the scene editor | [Editor Overview](editor/overview.md) |

## The rest of this book

| Section | Contents |
|---|---|
| Architecture | [How the engine is put together](architecture/overview.md), the [entity component system](architecture/ecs.md), the [scene file format](architecture/scene-format.md) and [building a game from scenes](architecture/scene-driven-games.md) |
| Rendering | [What the renderer draws](rendering/overview.md) and how to use [materials](rendering/materials.md), [shadows](rendering/shadows.md), [sky lighting](rendering/ibl.md) and [post-processing](rendering/post-processing.md) |
| Systems | [Physics](systems/physics.md), [Text](systems/text.md) and [User Interface](systems/ui.md) |
| Reference | [API documentation](reference/api.md) generated from the source |
| Requirements | [What the engine must do](requirements/README.md), with the state of each requirement in the [index](requirements/catalog.md) |

The requirements section is the most precise record of known gaps: each requirement states a behaviour, how it is verified, and whether it is implemented yet.
