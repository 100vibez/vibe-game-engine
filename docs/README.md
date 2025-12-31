# Vibe Game Engine Documentation

Welcome to the Vibe game engine documentation. This directory contains comprehensive documentation for all engine features, architecture, and guides.

## Documentation Structure

```
docs/
├── README.md              # This file
├── architecture/          # Engine architecture and design
│   ├── overview.md        # High-level architecture
│   ├── ecs.md             # Entity Component System
│   ├── rendering.md       # Rendering pipeline
│   └── scene-format.md    # Scene serialization format
├── guides/                # How-to guides
│   ├── getting-started.md # Quick start guide
│   ├── creating-scenes.md # Scene creation
│   └── building.md        # Build instructions
└── api/                   # API documentation
    └── README.md          # API docs overview
```

## Quick Links

- [Getting Started](guides/getting-started.md) - Set up your first Vibe project
- [Architecture Overview](architecture/overview.md) - Understand how Vibe works
- [ECS Guide](architecture/ecs.md) - Entity Component System patterns
- [Scene Format](architecture/scene-format.md) - JSON scene specification

## Crate Documentation

Each crate has its own README with specific documentation:

| Crate | Description |
|-------|-------------|
| [vibe-core](../crates/vibe-core/README.md) | Core ECS, game loop, transforms |
| [vibe-renderer](../crates/vibe-renderer/README.md) | WebGPU rendering pipeline |
| [vibe-input](../crates/vibe-input/README.md) | Keyboard, mouse, touch input |
| [vibe-physics](../crates/vibe-physics/README.md) | Physics simulation (planned) |
| [vibe-audio](../crates/vibe-audio/README.md) | Audio playback (planned) |
| [vibe-assets](../crates/vibe-assets/README.md) | Asset loading and management |
| [vibe-scene](../crates/vibe-scene/README.md) | Scene serialization |
| [vibe-engine](../crates/vibe-engine/README.md) | Umbrella crate with prelude |

## Tools

| Tool | Description |
|------|-------------|
| [vibe-editor](../apps/vibe-editor/README.md) | Visual scene editor (Tauri) |

## API Reference

Generate API documentation with:

```bash
cargo doc --no-deps --open
```

## Contributing

See [CLAUDE.md](../CLAUDE.md) for development conventions and guidelines.
