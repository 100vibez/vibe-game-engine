# Vibe Game Engine

[![Status](https://img.shields.io/badge/status-active--development-brightgreen)](https://github.com)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.95%2B-orange.svg)](https://www.rust-lang.org)

A 3D game engine written in Rust. It renders with `wgpu`, on Vulkan, Metal or DirectX 12.

## Rendering Features

- **Lighting:** physically based materials, with directional, point and spot lights, ambient light, and light from a built-in sky
- **Shadows:** cascaded shadow maps for the sun, shadow maps for point and spot lights, and contact shadows
- **Materials:** metallic-roughness workflow with base colour, normal, metallic-roughness, emissive and occlusion textures, transparency and alpha cutoff
- **Effects:** SSAO, screen-space reflections, bloom, fog, tone mapping, and FXAA or TAA
- **Indirect light:** light that bounces between surfaces, from probes updated with rays in compute shaders; off by default

Each of these is covered by an [automated rendering test](devlog/status/rendering.md), which also lists the known gaps. The [rendering guide](docs/rendering/overview.md) shows how to use them.

## Technology Stack

| Component | Technology |
|-----------|------------|
| Language | Rust |
| Graphics | WebGPU via `wgpu` |
| ECS | A library behind `vibe_core::ecs` |
| Math | `glam` |
| Windowing | `winit` |
| Physics | `rapier3d` |
| Audio | `rodio`, with `lewton` and `hound` |
| Assets | `gltf`, `image` |

## Quick Start

### Prerequisites

- Rust 1.95+ ([Install Rust](https://rustup.rs/))

### Build

```bash
cargo build --all
```

### Run Demo Examples

```bash
# TAA Demo - Temporal anti-aliasing on thin geometry
cargo run -p taa-demo

# Fog Demo - Height and distance fog effects
cargo run -p fog-demo

# Contact Shadows Demo - Fine shadow detail
cargo run -p contact-shadows-demo

# Post-Processing Demo - HDR, Bloom, SSAO, Tonemapping
cargo run -p post-processing-demo

# IBL Demo - Environment reflections
cargo run -p ibl-demo

# Shadow Demo - Shadow mapping with PCF
cargo run -p shadow-demo
```

## Project Structure

```
vibe-game-engine/
├── crates/
│   ├── vibe-core/          # ECS, game loop, transforms, time
│   ├── vibe-renderer/      # WebGPU rendering, PBR, post-processing
│   ├── vibe-physics/       # Rapier3D physics integration
│   ├── vibe-physics-2d/    # Rapier2D physics, from the source of vibe-physics
│   ├── vibe-audio/         # Sounds, music, sound placed in 3D
│   ├── vibe-input/         # Keyboard, mouse, touch
│   ├── vibe-assets/        # GLTF loading, texture management
│   ├── vibe-scene/         # Scene serialization and loading
│   ├── vibe-text/          # Fonts and text layout
│   ├── vibe-editor/        # Visual scene editor, on egui
│   └── vibe-engine/        # Umbrella crate
├── examples/               # Demo applications
├── tools/                  # vibe-benchmark (frame times), vibe-reference (pictures against a path tracer)
├── assets/                 # Shared assets
├── devlog/                 # Development documentation
└── docs/                   # User documentation (mdBook)
```

## Documentation

- [Development Log](devlog/README.md) - Development status and roadmap
- [Rendering Guide](docs/rendering/overview.md) - How to use the renderer
- [Rendering State](devlog/status/rendering.md) - What works, and known problems
- [Rendering Roadmap](devlog/roadmap/render-engine.md) - Planned work

## Development

```bash
# Run tests
cargo test --all

# Format code
cargo fmt --all

# Lint
cargo clippy --all-targets

# Generate docs
cargo doc --no-deps --open
```

## Roadmap

See the [rendering roadmap](devlog/roadmap/render-engine.md). The other areas have no roadmap page; their open work is in the issues on GitHub.

## License

MIT License - see [LICENSE](LICENSE) for details.
