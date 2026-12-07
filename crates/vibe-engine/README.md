# vibe-engine

Umbrella crate for the Vibe game engine.

## Overview

`vibe-engine` is the main entry point for using Vibe. It re-exports all engine crates and provides a convenient prelude.

## Quick Start

Add to your `Cargo.toml`:

```toml
[dependencies]
vibe-engine = { path = "path/to/vibe/crates/vibe-engine" }
```

Create a simple application:

```rust
use vibe_engine::prelude::*;

fn main() {
    App::new()
        .add_plugin(CorePlugin)
        .add_plugin(RenderPlugin)
        .add_startup_system(setup)
        .run();
}

fn setup(mut commands: Commands) {
    // Camera
    commands.spawn((
        Name::new("Camera"),
        Transform::from_xyz(0.0, 5.0, 10.0).looking_at(Vec3::ZERO),
        Camera::perspective(60.0, 0.1, 1000.0),
    ));

    // Cube
    commands.spawn((
        Name::new("Cube"),
        Transform::default(),
        Mesh::cube(),
        Material::new([0.2, 0.6, 1.0, 1.0]),
    ));
}
```

## Re-exported Crates

| Crate | Module | Description |
|-------|--------|-------------|
| `vibe-core` | `core` | ECS, game loop, transforms |
| `vibe-renderer` | `renderer` | WebGPU rendering |
| `vibe-input` | `input` | Keyboard, mouse, touch |
| `vibe-assets` | `assets` | Asset loading |
| `vibe-scene` | `scene` | Scene serialization |
| `vibe-physics` | `physics` | Physics (planned) |
| `vibe-audio` | `audio` | Audio (planned) |

## Prelude

The prelude includes commonly used types:

```rust
use vibe_engine::prelude::*;

// Includes:
// - App, Plugin, Stage
// - Transform, GlobalTransform, Name
// - Camera, Mesh, Material
// - Keyboard, Mouse, KeyCode
// - Time, Commands, Query, Res, ResMut
// - Vec3, Quat, Mat4
// - And more...
```

## Direct Module Access

Access specific modules when needed:

```rust
use vibe_engine::core::*;
use vibe_engine::renderer::*;
use vibe_engine::input::*;
use vibe_engine::assets::*;
use vibe_engine::scene::*;
```

## Feature Flags

```toml
[dependencies.vibe-engine]
path = "path/to/vibe/crates/vibe-engine"
default-features = false
features = ["renderer", "input"]  # Select features
```

Available features:
- `default` - All features
- `renderer` - GPU rendering
- `input` - Input handling
- `assets` - Asset loading
- `scene` - Scene serialization
- `physics` - Physics simulation (planned)
- `audio` - Audio playback (planned)

## Examples

### Rotating Cube

```rust
use vibe_engine::prelude::*;

struct Rotator {
    speed: f32,
}
component!(Rotator);

fn main() {
    App::new()
        .add_plugin(CorePlugin)
        .add_plugin(RenderPlugin)
        .add_startup_system(setup)
        .add_system(Stage::Update, rotate)
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Transform::from_xyz(0.0, 5.0, 10.0).looking_at(Vec3::ZERO),
        Camera::perspective(60.0, 0.1, 1000.0),
    ));

    commands.spawn((
        Transform::default(),
        Mesh::cube(),
        Material::new([1.0, 0.5, 0.0, 1.0]),
        Rotator { speed: 1.0 },
    ));
}

fn rotate(time: Res<Time>, mut query: Query<(&mut Transform, &Rotator)>) {
    for (mut transform, rotator) in &mut query {
        transform.rotation *= Quat::from_rotation_y(rotator.speed * time.delta_seconds());
    }
}
```

### Input Handling

```rust
use vibe_engine::prelude::*;

fn player_input(
    keyboard: Res<Keyboard>,
    mouse: Res<Mouse>,
    mut query: Query<&mut Transform, With<Player>>,
) {
    for mut transform in &mut query {
        // Keyboard movement
        if keyboard.pressed(KeyCode::KeyW) {
            transform.position.z -= 0.1;
        }

        // Mouse look
        if mouse.pressed(MouseButton::Right) {
            let delta = mouse.delta();
            transform.rotation *= Quat::from_rotation_y(-delta.x * 0.01);
        }
    }
}
```

### Loading Scenes

```rust
use vibe_engine::prelude::*;
use vibe_engine::scene::{SceneDocument, SceneSpawner};

fn load_level(world: &mut World) {
    let scene = SceneDocument::load("levels/level1.vibe").unwrap();
    let _entity_map = SceneSpawner::spawn(world, &scene).unwrap();
}
```

## Version

```rust
println!("Vibe Engine v{}", vibe_engine::VERSION);
```

## Documentation

- [Getting Started Guide](../../docs/guides/getting-started.md)
- [Architecture Overview](../../docs/architecture/overview.md)
- [API Documentation](https://docs.rs/vibe-engine) (coming soon)

Generate local API docs:

```bash
cargo doc --no-deps --open
```

## License

MIT License - see LICENSE file in repository root.
