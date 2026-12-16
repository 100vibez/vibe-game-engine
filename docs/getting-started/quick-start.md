# Quick Start

This page takes you from a checkout of the repository to a running scene with your own behaviour in it.

## What you need

- The current stable Rust toolchain. The repository's `rust-toolchain.toml` selects it, so `rustup` installs the right one the first time you run `cargo`.
- A GPU and driver that support Vulkan, Metal or DirectX 12.

The engine is developed on Linux and macOS, and CI builds and tests it on Linux. Windows is expected to work through `wgpu`, but nothing checks it. There is no web or mobile build. See [Platforms](specs.md#platforms).

## Run an example

```bash
git clone https://github.com/100vibez/vibe-game-engine.git
cd vibe-game-engine
cargo run -p simple-scene
```

The first build compiles the whole engine and takes several minutes. A window opens with a few coloured shapes on a plane.

Each directory under `examples/` is a package you can run the same way:

| Example | Shows |
|---|---|
| `simple-scene` | A scene built in code |
| `game-from-scene` | A scene loaded from a JSON file |
| `sprite-game` | A small 2D game in pixel art, explained in [A Small 2D Game](a-small-2d-game.md) |
| `platformer` | A platformer in pixel art: tiles, physics in 2D and a camera that follows the character |
| `lighting-demo`, `multi-light-demo` | Directional, point and spot lights |
| `shadow-demo`, `csm-demo`, `contact-shadows-demo` | Shadows |
| `material-showcase`, `normal-mapping-demo`, `emissive-demo` | Materials and textures |
| `ibl-demo`, `skybox-demo` | Sky and sky lighting |
| `post-processing-demo`, `fog-demo`, `ssr-demo`, `taa-demo` | Effects and anti-aliasing |
| `all-features-demo` | Everything switched on |
| `physics-demo` | Rigid bodies falling and colliding |
| `stress-test` | Many objects |
| `sponza-viewer` | A walk through Intel Sponza, the scene that the engine is measured with. Its files are fetched first, see below |

### The demo game

The demo game is a project that the editor opens, in `demo/project/`, and a crate that runs it, in `demo/game/`. It is a grey scene of primitives for now; the plan of the game is in `devlog/roadmap/demo-game.md`.

```bash
cargo run -p vibe-demo                      # runs demo/project
cargo run -p vibe-demo -- <project folder>  # runs another project
cargo run -p vibe-editor                    # then File > Open Project... > demo/project
```

Its models, materials, sky and sounds are CC0 content from Poly Haven and OpenGameArt, about 32 MB. They are not in the repository: a script fetches them into `demo/project/Content/Fetched/`, which git ignores, and checks each file against its size and SHA-256 in `scripts/fetch_demo_content.json`. A second run downloads only what is missing or differs.

```bash
python3 scripts/fetch_demo_content.py                         # fetch and check
python3 scripts/fetch_demo_content.py --check                 # only check what is there
cargo test -p vibe-demo --test fetched_content -- --ignored   # the engine reads every file
```

The author and the licence of each item are in [`demo/project/CREDITS.md`](https://github.com/100vibez/vibe-game-engine/blob/develop/demo/project/CREDITS.md), which the script writes from the same manifest (`--credits`; `--check-credits` compares).

### Intel Sponza

The base scene of Intel Sponza is not in the repository. A script fetches it from Intel (4 GB), checks it and unpacks it into a folder that git ignores:

```bash
python3 scripts/fetch_sponza.py
cargo run --release -p sponza-viewer              # walk through it
cargo run --release -p vibe-benchmark -- sponza   # measure it
```

A copy in another place is named with `VIBE_SPONZA`, the path of its `.gltf` file. The keys are in the [README of the example](https://github.com/100vibez/vibe-game-engine/blob/develop/examples/sponza-viewer/README.md).

Credits: *Sponza 2022*, [Intel Sample Library](https://www.intel.com/content/www/us/en/developer/topic-technology/graphics-processing-research/samples.html), by Frank Meinl and Anton Kaplanyan. Commissioned by Frank Meinl, sponsored by Anton Kaplanyan. Reference photos by Katica Putica, Princino.photo, Dubrovnik, Croatia. Licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), "for personal use and educational use", with "limited commercial use for marketing and print purposes". The engine shows it with light of its own and with compressed textures. It is a test scene only and is not shipped with the engine.

## A scene in code

Add the engine as a path dependency of your own package:

```toml
[dependencies]
vibe-engine = { path = "../vibe-game-engine/crates/vibe-engine" }
```

Build a scene and hand it to `Game`, which opens the window and renders it:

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

    scene
        .spawn_plane()
        .scale(10.0, 1.0, 10.0)
        .color(Color::GRAY)
        .build();

    Game::new()
        .title("My Game")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}
```

`spawn_cube`, `spawn_sphere`, `spawn_plane`, `spawn_camera` and `spawn_empty` each return a builder. Position, rotation, scale, colour or material, a parent and tags can be set before `build()`, which returns the entity's id.

The built-in sky lights every scene, so objects are visible without a light. See [Rendering Basics](../rendering/basics.md) for lights and for the renderer's settings.

## A scene from a file

A scene can be saved as JSON and loaded when the game starts, or compiled into the binary:

```rust,no_run
use vibe_engine::prelude::*;

fn main() {
    // Read at start-up
    Game::new().scene("assets/main.vscene").run();
}
```

```rust,ignore
// Compiled in
Game::new()
    .scene_embedded(include_str!("../assets/main.vscene"))
    .run();
```

The file format is described in [Scene Format](../scenes/scene-format.md). If the file is missing or invalid, nothing is spawned, the engine logs the error once, and the resource `InitialSceneError` holds it, so that a system of the game can react ([REQ-SCENE-002](../requirements/scene/REQ-SCENE-002.md)).

## Add behaviour

Behaviour is written as systems: functions that run once per frame and ask for the data they need. A plugin registers them.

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

`Time`, `Keyboard`, `Mouse` and `Touches` are always available as resources. `Time::delta_secs()` is the time since the previous frame. A system runs in the phase `Update` unless it names another, once per rendered frame; a system of the phase `FixedStep` runs zero or more times in a frame, once for each fixed step ([Entity Component System](../architecture/ecs.md)).

To move around a scene while developing, add the built-in fly camera with `.plugin(FlyCameraPlugin)`: W, A, S and D move, Q and E go down and up, Shift moves faster, and the mouse turns the camera while the right button is held.

## Run the editor

```bash
cargo run -p vibe-editor
```

See the [editor guide](../editor/overview.md) for what it can do.

## Next

- [A Small 2D Game](a-small-2d-game.md): how the parts of a whole game fit
- [Features](features.md): what works today
- [Entity Component System](../architecture/ecs.md): entities, components, systems and resources
- [Rendering](../rendering/overview.md): lights, materials, shadows and effects
