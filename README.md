# Vibe Game Engine

[![Status](https://img.shields.io/badge/status-proof--of--concept-yellow)](https://github.com)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)

A cross-platform 3D game engine written in Rust, targeting WebGPU for modern graphics performance. Built with an Entity-Component-System (ECS) architecture for scalability and designed to run on desktop, web, and mobile platforms.

## Features

- **Modern Graphics**: WebGPU-based rendering pipeline with PBR-lite materials
- **Cross-Platform**: Native desktop (Windows, macOS, Linux), WebAssembly for browsers, and mobile support
- **ECS Architecture**: Powered by `bevy_ecs` for high-performance entity management
- **Physics Simulation**: Built-in collision detection and rigid body dynamics
- **Spatial Audio**: 3D positioned audio with platform-specific backends
- **Flexible Input**: Unified handling for keyboard, mouse, touch, and gamepad
- **Asset Pipeline**: GLTF model loading, texture support, and async asset management
- **Developer-Friendly**: Clean API with comprehensive documentation

## Technology Stack

- **Language**: Rust (for memory safety and performance)
- **Graphics**: WebGPU via `wgpu`
- **ECS**: `bevy_ecs`
- **Math**: `glam`
- **Windowing**: `winit`
- **Audio**: `rodio` (native) / Web Audio API (WASM)
- **Assets**: `gltf`, `image` crates

## Quick Start

### Prerequisites

- Rust 1.75 or higher ([Install Rust](https://rustup.rs/))
- For WASM builds: `wasm-pack` ([Install wasm-pack](https://rustwasm.github.io/wasm-pack/installer/))

### Build All Crates

```bash
cargo build --all
```

### Run the Example Game

The project includes an endless runner demo showcasing the engine's capabilities:

```bash
cargo run --example endless-runner
```

### Build for WebAssembly

```bash
# Build the WASM target
cargo build --target wasm32-unknown-unknown --release

# Or use wasm-pack for a complete web bundle
wasm-pack build --target web
```

Serve the generated files with any HTTP server:

```bash
python -m http.server 8080
# Or use: npx serve
```

## Project Structure

```
vibe-game-engine/
├── crates/
│   ├── vibe-core/          # ECS core, game loop, time management
│   ├── vibe-renderer/      # WebGPU rendering, cameras, meshes
│   ├── vibe-physics/       # Collision detection, physics simulation
│   ├── vibe-audio/         # Audio playback and resource management
│   ├── vibe-input/         # Cross-platform input handling
│   ├── vibe-assets/        # Asset loading and caching
│   └── vibe-engine/        # Umbrella crate re-exporting all modules
├── examples/
│   └── endless-runner/     # Sample 3D side-scrolling endless runner
├── assets/                 # Shared assets for examples
└── Cargo.toml              # Workspace configuration
```

## Documentation

- [docs/specs.md](docs/specs.md) - Technical specifications and architecture
- [docs/roadmap.md](docs/roadmap.md) - Development roadmap and milestones
- [PROGRESS.md](PROGRESS.md) - Current implementation status
- [EDITOR-STATUS.md](EDITOR-STATUS.md) - Visual editor status and next steps

## Development

### Running Tests

```bash
cargo test --all
```

### Code Formatting

```bash
cargo fmt --all
```

### Linting

```bash
cargo clippy --all-targets
```

### Generate Documentation

```bash
cargo doc --no-deps --open
```

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Status

This is a proof-of-concept game engine. See [ROADMAP.md](ROADMAP.md) for planned features and current progress.
