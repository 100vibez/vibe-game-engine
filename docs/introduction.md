# Vibe Game Engine Documentation

Welcome to the Vibe game engine documentation. This directory contains comprehensive documentation for all engine features, architecture, and guides.

## Documentation Structure

```
docs/
├── README.md              # This file
├── specs.md               # Technical specifications
├── roadmap.md             # Development roadmap
├── architecture/          # Engine architecture and design
│   ├── overview.md        # High-level architecture
│   ├── ecs.md             # Entity Component System
│   ├── rendering.md       # Rendering pipeline
│   ├── rendering-pipeline.md  # AAA rendering details
│   ├── physics.md         # Physics system (Rapier)
│   ├── ui-system.md       # vibe-ui framework
│   ├── scene-format.md    # Scene serialization format
│   └── scene-driven-games.md  # High-level game API
├── guides/                # How-to guides
│   └── getting-started.md # Quick start guide
└── api/                   # API documentation
    └── README.md          # API docs overview
```

## Quick Links

### Planning & Status
- [specs.md](specs.md) - Technical specifications and architecture
- [roadmap.md](roadmap.md) - Development roadmap and milestones
- [../PROGRESS.md](../PROGRESS.md) - Current implementation status
- [../EDITOR-STATUS.md](../EDITOR-STATUS.md) - Visual editor status

### Architecture
- [Architecture Overview](architecture/overview.md) - High-level engine design
- [ECS Guide](architecture/ecs.md) - Entity Component System patterns
- [Rendering Pipeline](architecture/rendering-pipeline.md) - PBR rendering details
- [Physics System](architecture/physics.md) - Rapier integration
- [UI System](architecture/ui-system.md) - vibe-ui framework
- [Scene Format](architecture/scene-format.md) - JSON scene specification

### Guides
- [Getting Started](guides/getting-started.md) - Set up your first Vibe project

## Crate Documentation

Each crate has its own README with specific documentation:

| Crate | Description |
|-------|-------------|
| [vibe-core](../crates/vibe-core/README.md) | Core ECS, game loop, transforms |
| [vibe-renderer](../crates/vibe-renderer/README.md) | WebGPU rendering pipeline |
| [vibe-input](../crates/vibe-input/README.md) | Keyboard, mouse, touch input |
| [vibe-physics](../crates/vibe-physics/README.md) | Physics simulation (Rapier) |
| [vibe-audio](../crates/vibe-audio/README.md) | Audio playback |
| [vibe-assets](../crates/vibe-assets/README.md) | Asset loading and management |
| [vibe-scene](../crates/vibe-scene/README.md) | Scene serialization |
| [vibe-ui](../crates/vibe-ui/README.md) | Native UI framework |
| [vibe-engine](../crates/vibe-engine/README.md) | Umbrella crate with prelude |

## Tools

| Tool | Description |
|------|-------------|
| [vibe-editor](../crates/vibe-editor/README.md) | Native visual scene editor |

## API Reference

Generate API documentation with:

```bash
cargo doc --no-deps --open
```

## Contributing

See [CLAUDE.md](../CLAUDE.md) for development conventions and guidelines.
