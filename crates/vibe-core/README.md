# vibe-core

Core foundation crate for the Vibe game engine.

## Overview

`vibe-core` provides the fundamental building blocks for Vibe:

- **ECS** - The module `ecs`: the one place that names the library `bevy_ecs`, and the macros that declare components, resources and events
- **Game Loop** - A frame of six phases (`Phase`) for each frame of the window, with `winit`, a fixed step (`FixedTime`) and events
- **Transforms** - Position, rotation, scale with hierarchy support
- **Time Management** - Delta time, elapsed time, frame counting
- **Plugin System** - Modular feature extension

## Features

### Components

| Component | Description |
|-----------|-------------|
| `Transform` | Local position, rotation (quaternion), scale |
| `GlobalTransform` | Computed world-space transform |
| `Name` | Debug name for entities |
| `Parent` | Runtime parent entity reference |
| `Children` | Runtime children entity list |
| `EntityId` | Persistent UUID for serialization |
| `ParentId` | Serializable parent UUID |
| `ChildrenIds` | Serializable children UUIDs |

### Resources

| Resource | Description |
|----------|-------------|
| `Time` | Frame timing information |
| `Clock` | Where the length of a frame comes from. A test sets it |

### Systems

| System | Description |
|--------|-------------|
| `propagate_transforms` | Computes `GlobalTransform` from the hierarchy, for what changed |

## Usage

### Basic Setup

```rust
use vibe_core::prelude::*;

fn main() {
    App::new()
        .add_plugin(CorePlugin)
        .add_startup_system(setup)
        .add_system(Stage::Update, my_system)
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Name::new("Player"),
        Transform::from_xyz(0.0, 1.0, 0.0),
    ));
}
```

### Transform Operations

```rust
// Create transforms
let t = Transform::default();
let t = Transform::from_xyz(1.0, 2.0, 3.0);
let t = Transform::from_rotation(Quat::from_rotation_y(0.5));
let t = Transform::from_scale(Vec3::splat(2.0));

// Combine
let t = Transform::from_xyz(0.0, 1.0, 0.0)
    .with_rotation(Quat::from_rotation_y(PI))
    .with_scale(Vec3::new(1.0, 2.0, 1.0));

// Look at target
let t = Transform::from_xyz(0.0, 5.0, 10.0)
    .looking_at(Vec3::ZERO);

// Get matrix
let matrix = transform.compute_matrix();
```

### Time Access

```rust
fn update(time: Res<Time>) {
    let dt = time.delta_seconds();
    let elapsed = time.elapsed_seconds();
    let frame = time.frame_count();
}
```

### Entity Hierarchy

```rust
fn setup(mut commands: Commands) {
    // Create parent
    let parent = commands.spawn((
        Name::new("Parent"),
        Transform::default(),
    ));

    // Create child
    commands.spawn((
        Name::new("Child"),
        Transform::from_xyz(1.0, 0.0, 0.0),
        Parent(parent),
    ));
}
```

## Serialization

All components support JSON serialization:

```rust
use serde_json;

let transform = Transform::from_xyz(1.0, 2.0, 3.0);
let json = serde_json::to_string(&transform)?;
let loaded: Transform = serde_json::from_str(&json)?;
```

## Dependencies

- `bevy_ecs` - Entity Component System
- `glam` - Math library (vectors, matrices, quaternions)
- `winit` - Window and event handling
- `serde` - Serialization
- `uuid` - Unique identifiers

## License

MIT License - see LICENSE file in repository root.
