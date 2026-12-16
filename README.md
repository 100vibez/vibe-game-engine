# Vibe Game Engine

[![Status](https://img.shields.io/badge/status-active--development-brightgreen)](https://github.com)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org)

A game engine for 3D and 2D games, written in Rust, with a visual editor. It renders with `wgpu`, on Vulkan, Metal or DirectX 12.

## Features

- **Lighting:** physically based materials; directional, point and spot lights in physical units; light from a built-in sky, with the air of aerial perspective and fog lit by the sun and the sky
- **Shadows:** cascaded shadow maps for the sun, shadow maps for point and spot lights, and contact shadows
- **Indirect light:** light probes updated with rays in compute shaders, with volumes of denser probes for rooms; reflection probes placed by hand
- **Materials:** metallic-roughness workflow with base colour, normal, metallic-roughness, emissive and occlusion textures, transparency and alpha cutoff
- **Effects:** SSAO, screen-space reflections, bloom, exposure that is automatic and local to bright regions, tone mapping, and FXAA or TAA
- **2D:** sprites, sheets and frame lists, tile maps, layers that follow the camera, a camera that keeps pixel art sharp, and physics in 2D with a character controller
- **Game systems:** physics in 3D with a character controller, input with actions and recorded input, sound placed in 3D, menus, and text on the screen and in the world
- **Scenes:** `.vscene` files with instances of other scenes, packed for a build
- **Editor:** builds scenes, edits the components that a game defines, plays the game in its viewport while the scene stays editable, and builds the game

The [Features](docs/getting-started/features.md) page of the book lists what works, with links to each guide. Each rendering feature is covered by an [automated rendering test](devlog/status/rendering.md), which also lists the known gaps.

## Technology Stack

| Component | Technology |
|-----------|------------|
| Language | Rust |
| Graphics | WebGPU via `wgpu` |
| ECS | A library behind `vibe_core::ecs` |
| Math | `glam` |
| Windowing | `winit` |
| Physics | `rapier3d`, and `rapier2d` for 2D |
| Audio | `rodio`, with `lewton` and `hound` |
| Assets | `gltf`, `image` |
| Text | `cosmic-text` |
| Editor interface | `egui` |

## Quick Start

### Prerequisites

- The stable Rust toolchain ([Install Rust](https://rustup.rs/)). `rust-toolchain.toml` selects it.
- A GPU and driver that support Vulkan, Metal or DirectX 12.

### Build

```bash
cargo build --all
```

### Run

```bash
cargo run -p vibe-editor        # the editor; File > Open Project... > demo/project
cargo run -p vibe-demo          # the demo game, a first-person puzzle game in demo/
cargo run -p platformer         # a platformer in pixel art, with physics in 2D
cargo run -p sprite-game        # a small 2D game
cargo run -p game-from-scene    # a game whose content is a scene file
cargo run --release -p sponza-viewer   # the reference scene; fetch it first with scripts/fetch_sponza.py
```

The demo game's models, materials and sounds are fetched with `python3 scripts/fetch_demo_content.py`. The other examples, one for each rendering feature, are in `examples/`; the [Quick Start](docs/getting-started/quick-start.md) of the book goes further.

## Project Structure

```
vibe-game-engine/
├── crates/
│   ├── vibe-ecs/           # The ECS, and the border to the ECS library
│   ├── vibe-core/          # App, phases of the frame, transforms, time; shows the ECS as vibe_core::ecs
│   ├── vibe-renderer/      # WebGPU rendering, PBR, post-processing, sprites
│   ├── vibe-physics/       # Rapier3D physics integration
│   ├── vibe-physics-2d/    # Rapier2D physics, from the source of vibe-physics
│   ├── vibe-audio/         # Sounds, music, sound placed in 3D, sounds computed from a description
│   ├── vibe-input/         # Keyboard, mouse, touch, actions, recorded input
│   ├── vibe-assets/        # glTF loading, textures, projects, asset packs
│   ├── vibe-scene/         # Scene files and their loading
│   ├── vibe-text/          # Fonts and text layout
│   ├── vibe-engine/        # Umbrella crate: the game, scenes, the frame of the renderer
│   ├── vibe-editor/        # Visual editor, on egui; a program of its own
│   └── integration-tests/  # Tests across crates
├── demo/                   # The demo game: its project (demo/project) and its crate (demo/game)
├── examples/               # Example programs
├── tools/                  # vibe-benchmark (frame times), vibe-reference (pictures against a path tracer), sound-study
├── scripts/                # Checks run by CI, fetch scripts for content
├── assets/                 # Shared assets
├── devlog/                 # Development status, roadmaps, research
└── docs/                   # User documentation (mdBook): guides, requirements, decision records
```

## Documentation

- [The book](https://100vibez.github.io/vibe-game-engine/), built from `docs/` (`scripts/docs.sh` serves it locally)
- [Development Log](devlog/README.md): status and roadmaps
- [Editor State](devlog/status/editor.md) and [Rendering State](devlog/status/rendering.md): what works, and known problems
- [Requirements](docs/requirements/README.md) and [decision records](docs/decisions/)
- [Contributing](CONTRIBUTING.md) and [Git Workflow](GIT_WORKFLOW.md)

## Development

```bash
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings   # as CI runs it
cargo test
python3 scripts/code_standards.py                         # file, function, nesting and unwrap limits
cargo doc --no-deps --open
```

## Roadmap

The [rendering roadmap](devlog/roadmap/render-engine.md) and its [backlog](devlog/roadmap/rendering-backlog.md), and the plan of the [demo game](devlog/roadmap/demo-game.md). The other open work is in the issues on GitHub.

## License

MIT License - see [LICENSE](LICENSE) for details.
