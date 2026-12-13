# vibe-engine

The crate that a game depends on. It re-exports the engine crates, holds `Game`, which opens the window and draws a scene, and has a prelude with the names that most games need.

## Quick Start

Add the engine as a path dependency:

```toml
[dependencies]
vibe-engine = { path = "../vibe-game-engine/crates/vibe-engine" }
```

Build a scene and hand it to `Game`:

```rust,no_run
use vibe_engine::prelude::*;

fn main() {
    let mut scene = SceneDocument::new("My Scene");

    scene
        .spawn_camera()
        .position(0.0, 3.0, 6.0)
        .looking_at(Vec3::ZERO)
        .build();

    scene
        .spawn_cube()
        .position(0.0, 0.5, 0.0)
        .color(Color::RED)
        .build();

    Game::new().title("My Game").scene_document(scene).run();
}
```

A scene saved as JSON is loaded with `Game::new().scene("assets/main.vscene").run()`.

## Behaviour

Behaviour is written as systems, which a plugin adds:

```rust,no_run
use vibe_engine::prelude::*;

struct SpinPlugin;

impl Plugin for SpinPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(spin_meshes);
    }
}

/// Turns every mesh while the space bar is held.
fn spin_meshes(
    keyboard: Res<Keyboard>,
    time: Res<Time>,
    mut meshes: Query<&mut Transform, With<Mesh>>,
) {
    if !keyboard.pressed(KeyCode::Space) {
        return;
    }
    for mut transform in &mut meshes {
        transform.rotation *= Quat::from_rotation_y(time.delta_secs());
    }
}

fn main() {
    let mut scene = SceneDocument::new("Spin");
    scene.spawn_camera().position(0.0, 2.0, 5.0).looking_at(Vec3::ZERO).build();
    scene.spawn_cube().color(Color::BLUE).build();

    Game::new().scene_document(scene).plugin(SpinPlugin).run();
}
```

## Modules

| Module | What it holds |
|--------|---------------|
| `prelude` | The names that most games need |
| `core` | `vibe-core`: the app, the frame loop, transforms, time |
| `ecs` | Entities, components, systems and resources |
| `math` | `Vec3`, `Quat`, `Color` and the other math types |
| `render` | The renderer settings of a game, the fly camera, drawing without a window |
| `renderer` | `vibe-renderer`: drawing with wgpu |
| `input` | `vibe-input`: keyboard, mouse, touch and named actions |
| `assets` | `vibe-assets`: loading and packing meshes and textures |
| `scene` | `vibe-scene`: scenes and their files |
| `physics` | `vibe-physics`: rigid bodies and colliders |
| `audio` | `vibe-audio`: sounds and music, volumes, sound placed in the world |
| `advanced` | Low-level types that may change between versions |

`DefaultPlugins` adds the core, input, asset and physics plugins to an `App`. `Game` adds them itself.

## Features

Both are on by default. They choose the encoders for compressed textures (see `render::TextureSettings`):

- `encoder-block-compression`
- `encoder-texture-compressor`

## Documentation

- [Quick Start](../../docs/getting-started/quick-start.md)
- [Architecture Overview](../../docs/architecture/overview.md)

The API documentation is built with `cargo doc --no-deps -p vibe-engine --open`.

## License

MIT License - see LICENSE file in repository root.
