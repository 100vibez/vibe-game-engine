# Quick Start

This page takes you from a checkout of the repository to a running scene with your own behaviour in it.

To start your own game, check the prerequisites, [clone the repository](#run-an-example), then go straight to [A scene in code](#a-scene-in-code). The demos and their asset downloads are optional. For an editor workflow, follow [Your first project](first-project.md).

## What you need

- The current stable Rust toolchain. The repository's `rust-toolchain.toml` selects it, so `rustup` installs the right one the first time you run `cargo`.
- A desktop display and a GPU and driver that support Vulkan, Metal or DirectX 12. OpenGL is not supported.

On Ubuntu, the CI build installs `libasound2-dev` and `libudev-dev` for audio and device input. You also need Git to clone the repository.

See [Platforms](specs.md#platforms) for tested environments and current limitations.

## Run an example

```bash
git clone https://github.com/100vibez/vibe-game-engine.git
cd vibe-game-engine
cargo run --locked -p simple-scene
```

The first build can take several minutes. Look for a red cube and a green sphere on a plane. This example needs no separate asset download. Without a display, `cargo check --locked -p simple-scene` checks compilation only.

Each directory under `examples/` is a package you can run the same way:

| Example | Shows |
|---|---|
| `simple-scene` | A scene built in code |
| `game-from-scene` | A scene loaded from a `.vscene` file |
| `sprite-game` | A small 2D game in pixel art, explained in [A Small 2D Game](a-small-2d-game.md) |
| `platformer` | A platformer in pixel art: tiles, physics in 2D and a camera that follows the character |
| `lighting-demo`, `multi-light-demo` | Directional, point and spot lights |
| `shadow-demo`, `csm-demo`, `contact-shadows-demo` | Shadows |
| `material-showcase`, `normal-mapping-demo`, `emissive-demo` | Materials and textures |
| `ibl-demo`, `skybox-demo` | Sky and sky lighting |
| `post-processing-demo`, `fog-demo`, `ssr-demo`, `taa-demo` | Effects and anti-aliasing |
| `all-features-demo` | A gallery of lighting, material and post-processing effects |
| `physics-demo` | Rigid bodies falling and colliding |
| `stress-test` | Many objects |
| `sponza-viewer` | A walk through Intel Sponza, the scene that the engine is measured with. Its files are fetched first, see below |

### The demo game

The demo is a first-person puzzle game. Its project in `demo/project/` opens in the Courtyard. The Rust package in `demo/game/` runs the game.

Fetch the CC0 models, materials, sky and sounds first. The script checks the size and SHA-256 of each file against `scripts/fetch_demo_content.json`. A warning about a JPEG means that a blended material can appear opaque because the picture has no alpha channel. A verified file can still give this warning. Git ignores the downloaded files in `demo/project/Content/Fetched/`.

```bash
python3 scripts/fetch_demo_content.py
python3 scripts/fetch_demo_content.py --check
cargo run -p vibe-demo
```

If the check fails, run the fetch command again. It skips files that already match. To verify that the engine can read the assets, run `cargo test -p vibe-demo --test fetched_content -- --ignored`.

To edit the demo, run `cargo run -p vibe-editor` and select the `demo/project` folder in the project browser. Open only projects you trust. The editor can build the game and run project code before you press Play.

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

From the repository root, create a package beside the checkout. The paths below assume the checkout is named `vibe-game-engine`.

```bash
cargo new --bin ../my-game
```

Add the following line under the existing `[dependencies]` heading in `../my-game/Cargo.toml`.

```toml
vibe-engine = { path = "../vibe-game-engine/crates/vibe-engine" }
```

If Cargo says that the package “believes it’s in a workspace”, check the directory above `my-game`. Move the game and engine checkout together outside the enclosing workspace, or add an empty `[workspace]` table at the end of the game’s manifest to keep this standalone package independent.

Replace `../my-game/src/main.rs` with this program. It builds a scene and hands it to `Game` to open a window and draw it.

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

Run `cargo run --manifest-path ../my-game/Cargo.toml` from the engine checkout. A red cube should stand on a grey plane. See [building the executable](../shipping/package.md#a-game-built-entirely-in-code) to run it without Cargo.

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

Replace the same `main.rs` with the program below and run the previous command again. Hold Space to rotate the blue cube.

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

[Build Sun Sort](sun-sort.md) to turn the starter package into a playable game with a score, a restart key and a test.

- [Your first project](first-project.md) connects a Rust game to an editor project.
- [A Small 2D Game](a-small-2d-game.md): how the parts of a whole game fit
- [Features](features.md): what works today
- [Entity Component System](../architecture/ecs.md): entities, components, systems and resources
- [Rendering](../rendering/overview.md): lights, materials, shadows and effects
