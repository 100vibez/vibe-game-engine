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

The libraries that the engine, the editor and the tools use directly, with the versions that their manifests require. `Cargo.lock` holds the exact versions in use; the root `Cargo.toml` says why each one is there.

**Language and platform**

| Part | Technology | Version |
|---|---|---|
| Language | Rust, the stable toolchain (`rust-toolchain.toml`) | current stable |
| Graphics | `wgpu`: Vulkan, Metal, DirectX 12 | 31 |
| Shaders | WGSL | |
| Windows and events | `winit` | 0.30 |
| Waiting on the GPU | `pollster` | 1 |

**Engine**

| Part | Technology | Version | Used by |
|---|---|---|---|
| Entity component system | The ECS library, private to `vibe-ecs` ([ADR-0012](docs/decisions/ADR-0012-ecs-border.md)) | 0.20 | `vibe-ecs` |
| Math | `glam` | 0.33 | all crates |
| Physics in 3D | `rapier3d` | 0.36 | `vibe-physics` |
| Physics in 2D | `rapier2d` | 0.36 | `vibe-physics-2d` |
| Sound device and mixing | `rodio`, with `lewton` (Ogg Vorbis) and `hound` (WAV) | 0.23 | `vibe-audio` |
| Fonts and text layout | `cosmic-text`, with `unicode-script`; the font JetBrains Mono (bundled) | 0.19, 0.5 | `vibe-text` |
| Models | `gltf`, with `KHR_materials_emissive_strength` | 1.4 | `vibe-assets` |
| Images | `image`, with HDR | 0.25 | `vibe-assets`, `vibe-engine`, `vibe-editor` |
| Compressed textures | `block_compression` (BC1 to BC5, BC7), `texture-compressor`, `ktx2` | 0.11.0, 0.2.4, 0.5 | `vibe-assets` |
| Packs | `zstd`, `lz4_flex`, `xxhash-rust`, `memmap2` | 0.14, 0.14, 0.8, 0.9 | `vibe-assets` |
| Binary scenes | `postcard` | 1.1 | `vibe-scene` |
| Serialization | `serde`, `serde_json`, `toml` | 1.0, 1.0, 1 | most crates |
| Identifiers | `uuid` | 1.0 | most crates |
| GPU data | `bytemuck` | 1.24 | `vibe-renderer`, `vibe-engine`, `vibe-assets`, `vibe-editor` |
| Work on several threads | `rayon` | 1.10 | `vibe-assets` |
| Errors and logs | `thiserror`, `log` | 2.0, 0.4 | all crates |

**Editor**

| Part | Technology | Version |
|---|---|---|
| Interface | `egui`, drawn by the editor's own painter ([ADR-0002](docs/decisions/ADR-0002-editor-ui-toolkit.md), [ADR-0015](docs/decisions/ADR-0015-editor-egui-painter.md)) | 0.38 |
| Window events for the interface | `egui-winit` | 0.38 |
| Panes that dock | `egui_tiles` | 0.19 |
| Tests of the interface, with snapshots | `egui_kittest` | 0.38 |
| File dialogs | `rfd` | 0.18 |
| Folders of the system, opening links | `dirs-next`, `open` | 2.0, 5 |
| Fonts and icons | Inter, Phosphor (bundled) | |

**Tools and checks**

| Part | Technology |
|---|---|
| Documentation | mdBook (`docs/`), rustdoc |
| Checks of CI | Python 3 scripts in `scripts/`; `cargo-deny` (`deny.toml`) |
| Sound study | Python, in `tools/sound-study` |

## Quick Start

### Prerequisites

- The stable Rust toolchain ([Install Rust](https://rustup.rs/)). `rust-toolchain.toml` selects it.
- A GPU and driver that support Vulkan, Metal or DirectX 12.

### Build

```bash
cargo build --all
```

### Run

For the demo game, fetch its assets first with `python3 scripts/fetch_demo_content.py`. The [Quick Start](docs/getting-started/quick-start.md) explains how to verify the files. To try the engine without that download, run `cargo run --locked -p simple-scene`.

Open only trusted projects in the editor. It can build and run project code before Play.

```bash
cargo run -p vibe-editor        # the editor; File > Open Project... > demo/project
cargo run -p vibe-demo          # the demo game, a first-person puzzle game in demo/
cargo run -p platformer         # a platformer in pixel art, with physics in 2D
cargo run -p sprite-game        # a small 2D game
cargo run -p game-from-scene    # a game whose content is a scene file
cargo run --release -p sponza-viewer   # the reference scene; fetch it first with scripts/fetch_sponza.py
```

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
