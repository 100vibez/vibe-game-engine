# Vibe Game Engine

[![Status](https://img.shields.io/badge/status-active--development-brightgreen)](https://github.com)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)

A cross-platform 3D game engine written in Rust, targeting WebGPU for modern graphics performance. Features AAA-quality rendering with PBR materials, IBL, shadows, and advanced post-processing. Built with an Entity-Component-System (ECS) architecture for scalability.

## Rendering Features

### Core Rendering
- **Physically Based Rendering (PBR)** - Cook-Torrance BRDF with metallic-roughness workflow
- **Image-Based Lighting (IBL)** - GPU-computed environment maps with split-sum approximation
- **HDR Pipeline** - Full HDR rendering with multiple tonemapping operators
- **Multi-Light Support** - Directional, point, and spot lights (up to 100 lights)

### Shadows
- **Shadow Mapping** - PCF filtered shadows with configurable quality
- **Contact Shadows** - Screen-space ray marching for fine shadow detail

### Post-Processing
- **TAA (Temporal Anti-Aliasing)** - Halton jitter, motion vectors, neighborhood clamping
- **SSAO** - Screen-space ambient occlusion (16-64 samples)
- **Bloom** - 5-level mip chain with configurable intensity
- **FXAA** - Fast approximate anti-aliasing
- **Tonemapping** - Reinhard, ACES, Filmic, Uncharted 2, Exposure

### Atmospheric Effects
- **Fog System** - Linear, exponential, and exponential squared modes with height fog
- **Procedural Skybox** - Dynamic sky rendering

### Materials
- Metallic-roughness PBR workflow (glTF 2.0 compatible)
- Base color, normal, metallic-roughness, emissive, and AO textures
- Alpha cutoff support

## Technology Stack

| Component | Technology |
|-----------|------------|
| Language | Rust |
| Graphics | WebGPU via `wgpu` |
| ECS | `bevy_ecs` |
| Math | `glam` |
| Windowing | `winit` |
| Physics | `rapier3d` |
| Audio | `rodio` (native) / Web Audio (WASM) |
| Assets | `gltf`, `image` |

## Quick Start

### Prerequisites

- Rust 1.75+ ([Install Rust](https://rustup.rs/))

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
│   ├── vibe-audio/         # Audio playback
│   ├── vibe-input/         # Keyboard, mouse, touch, gamepad
│   ├── vibe-assets/        # GLTF loading, texture management
│   ├── vibe-scene/         # Scene serialization and loading
│   ├── vibe-ui/            # Immediate-mode UI framework
│   ├── vibe-editor/        # Visual scene editor
│   └── vibe-engine/        # Umbrella crate
├── examples/               # Demo applications
├── assets/                 # Shared assets
├── planning/               # Development documentation
└── docs/                   # User documentation (mdBook)
```

## Documentation

- [Planning Documents](planning/README.md) - Development status and roadmap
- [Rendering State](planning/current/rendering-state.md) - Current rendering capabilities
- [Rendering Roadmap](planning/roadmap/rendering.md) - Future rendering features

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

## Performance

Benchmarks on RTX 3060 at 1080p:

| Scene | Draw Calls | Frame Time | FPS |
|-------|------------|------------|-----|
| Simple (10 objects) | 15 | 2ms | 500+ |
| Medium (100 objects) | 150 | 8ms | 120+ |
| Complex (500 objects) | 700 | 16ms | 60 |

## Roadmap

### Completed
- Forward PBR pipeline
- IBL with GPU compute
- Shadow mapping with PCF
- TAA, Fog, Contact Shadows
- Post-processing (SSAO, Bloom, Tonemapping, FXAA)
- Basic visual editor

### In Progress
- SSR (Screen-Space Reflections)
- Volumetric lighting
- Advanced editor features

### Planned
- Clustered lighting (1000+ lights)
- Cascaded shadow maps
- GPU-driven rendering
- Ray tracing support

See [Rendering Roadmap](planning/roadmap/rendering.md) for details.

## License

MIT License - see [LICENSE](LICENSE) for details.
