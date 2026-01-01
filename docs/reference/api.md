# API Reference

This directory contains API documentation for the Vibe game engine.

## Generating Documentation

The primary API documentation is generated from Rust doc comments using `cargo doc`:

```bash
# Generate and open documentation
cargo doc --no-deps --open

# Generate for all crates including dependencies
cargo doc --open

# Generate documentation with private items
cargo doc --no-deps --document-private-items
```

## Crate Documentation

Each crate provides detailed API documentation:

| Crate | Description |
|-------|-------------|
| [vibe-core](../../crates/vibe-core/README.md) | Core ECS, transforms, time |
| [vibe-renderer](../../crates/vibe-renderer/README.md) | WebGPU rendering |
| [vibe-input](../../crates/vibe-input/README.md) | Input handling |
| [vibe-physics](../../crates/vibe-physics/README.md) | Physics (planned) |
| [vibe-audio](../../crates/vibe-audio/README.md) | Audio (planned) |
| [vibe-assets](../../crates/vibe-assets/README.md) | Asset loading |
| [vibe-scene](../../crates/vibe-scene/README.md) | Scene serialization |
| [vibe-engine](../../crates/vibe-engine/README.md) | Umbrella crate |

## Key Types

### Core Types

```rust
// Application
App, Plugin, Stage

// ECS
Entity, Component, Resource
Query, Commands, Res, ResMut

// Transforms
Transform, GlobalTransform
Parent, Children

// Time
Time
```

### Renderer Types

```rust
// Rendering
Camera, Projection
Mesh, MeshData, GpuMesh
Material, Vertex
RenderContext, RenderPlugin
```

### Input Types

```rust
// Input
Keyboard, Mouse, Touches
KeyCode, MouseButton
InputActions, TouchPhase
```

### Asset Types

```rust
// Assets
Handle<T>, Assets<T>
AssetId, LoadState
AssetPath, AssetMeta
Texture, GltfScene
```

### Scene Types

```rust
// Scene
SceneDocument, EntityData
ComponentData, SceneSpawner
EntityIdMap, SceneError
```

## Documentation Standards

All public items should have:

1. **Summary** - One-line description
2. **Details** - Extended explanation if needed
3. **Examples** - Code showing usage
4. **Panics** - Document panic conditions
5. **Errors** - Document error conditions

Example:

```rust
/// Spawns a new entity with the given components.
///
/// Creates an entity in the ECS world and attaches all provided
/// components to it.
///
/// # Arguments
///
/// * `components` - Tuple of components to attach
///
/// # Returns
///
/// The `Entity` ID of the spawned entity.
///
/// # Example
///
/// ```
/// let entity = commands.spawn((
///     Transform::default(),
///     Name::new("Player"),
/// )).id();
/// ```
pub fn spawn<T: Bundle>(&mut self, components: T) -> EntityCommands {
    // ...
}
```

## Online Documentation

When published to crates.io, documentation will be available at:

- https://docs.rs/vibe-engine
- https://docs.rs/vibe-core
- https://docs.rs/vibe-renderer
- etc.
