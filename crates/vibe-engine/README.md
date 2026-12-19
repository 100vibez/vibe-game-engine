# vibe-engine

Use `vibe-engine` to build a game. Import `vibe_engine::prelude::*` for common
types and use `Game` to open a window and draw a scene. The
[Quick Start](https://docs-next.vibe-engine.com/getting-started/quick-start)
covers setup and running an example.

## Draw a cube

If your game and the engine checkout are in sibling directories, add this
dependency to your game's `Cargo.toml`.

```toml
[dependencies]
vibe-engine = { path = "../vibe-game-engine/crates/vibe-engine" }
```

In `src/main.rs`, build the scene and hand it to `Game`.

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

To open a saved scene, use `Game::new().scene("assets/main.vscene").run()`.

## Add behaviour

`Game` installs `DefaultPlugins` and sets up rendering. See
[Plugins](https://docs-next.vibe-engine.com/architecture/app-and-frame-loop#plugins)
for the full list, including camera views, the [game UI](https://docs-next.vibe-engine.com/systems/ui)
in `vibe_engine::ui` and audio.

Add your own plugin to run a system. This one turns the cube while you hold
the space bar.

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

## Features

The texture encoders `encoder-block-compression` and `encoder-texture-compressor`
are enabled by default. The optional `physics-2d` feature enables registration of
2D scene components and colliders from tile maps. For simulation, depend on
`vibe-physics-2d` and add its physics plugin. See the
[API guide](https://docs-next.vibe-engine.com/reference/api) for how to build
rustdoc with your features and find the platformer example.

## License

MIT License - see LICENSE file in repository root.
