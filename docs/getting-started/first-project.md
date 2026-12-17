# Your first project

Build a small game that runs from an editor project and from a packaged folder. Choose a cube in a 3D scene or a 2D character drawn from a sprite sheet. Both use the same Rust launcher.

## Before you start

Follow [Quick Start](quick-start.md#what-you-need) through [creating the external Cargo package](quick-start.md#a-scene-in-code). Use the same checkout for the editor and the dependency. Keep the starter program if you want to compare it later. The steps below replace it.

Run the commands from the engine repository root. Start the editor.

```bash
cargo run --locked -p vibe-editor
```

> Only open projects you trust. When a project names a game package, the editor can build it and run its code before you press Play.

Choose **New Project**, set the location to the **my-game** directory beside the checkout and enter **Trail** as the project name. Use **Sun and Sky** for 3D or **Empty** for 2D. Click **Create**. The saved start scene opens. Close the editor before editing project files outside it.

```text
my-game/
  Cargo.toml
  src/main.rs
  Trail/
    Trail.vproject
    Config/Rendering.json
    Content/Scenes/Main.vscene
```

## Connect the game

Append this section to the new `Trail/Trail.vproject` file. The package name must match `[package].name` in the Cargo manifest. The manifest path starts in the folder containing the project file.

```toml
[game]
package = "my-game"
manifest = "../Cargo.toml"
```

Replace `../my-game/src/main.rs` with the following launcher.

```rust,no_run
use std::path::PathBuf;
use vibe_engine::assets::project::{Project, project_beside_program};
use vibe_engine::Game;

fn main() {
    let folder = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(project_beside_program)
        .expect("Pass the project folder or put the project beside the program");
    let project = Project::open(&folder).expect("Could not read the project");
    Game::new().project(project).run();
}
```

The editor passes the project folder as the first argument. A standalone build can find the project beside its executable. Keeping `Game::project` and `Game::run` in this path also lets the editor ask the game to build packs with its own component types. See the [demo launcher](https://github.com/100vibez/vibe-game-engine/blob/develop/demo/game/src/main.rs) and [project lookup](https://github.com/100vibez/vibe-game-engine/blob/develop/demo/game/src/lib.rs) for a larger example.

## Make the 3D scene

1. Reopen Trail. Right-click in the Hierarchy and choose **Create > Cube**.
2. Select the cube. In the Inspector, set Position Y to `0.5`. The bottom of the cube should meet the floor.
3. Save with Ctrl+S or Cmd+S on macOS. Leave the start scene at `Scenes/Main.vscene`.
4. Continue to [Run the project](#run-the-project). The game looks through the scene camera. Orbiting the editor camera alone does not change this view.

## Make the 2D scene

Use a fresh **Empty** project for this route. Copy one image from the checkout into the project. It is a 4 × 3 sheet with 16 × 24 pixel frames, as defined in [hero.vsheet](https://github.com/100vibez/vibe-game-engine/blob/develop/examples/sprite-game/assets/sprites/hero.vsheet). No download is needed.

```bash
cp examples/sprite-game/assets/sprites/hero.png ../my-game/Trail/Content/hero.png
```

With the editor closed, replace just the empty `entities` array in `Trail/Content/Scenes/Main.vscene` with this array. Keep the surrounding document, including its original scene ID. The camera looks along negative Z. The sprite uses the upper left frame of the image.

```json
[
  {
    "id": "10000000-0000-4000-8000-000000000001",
    "name": "Camera",
    "transform": { "position": [0.0, 0.0, 10.0] },
    "components": {
      "Camera": {
        "projection": {
          "Orthographic": { "height": 6.0, "near": 0.1, "far": 100.0 }
        }
      }
    }
  },
  {
    "id": "10000000-0000-4000-8000-000000000002",
    "name": "Character",
    "components": {
      "Sprite": {
        "picture": "Content/hero.png",
        "rect": { "x": 0, "y": 0, "width": 16, "height": 24 },
        "pixels_per_unit": 16.0
      }
    }
  }
]
```

The [2D editor view](../editor/user-interface.md#2d-mode) helps with placement. The scene camera controls what the game sees. This example uses the project’s renderer settings. For a fixed pixel grid and a dedicated 2D rendering setup see [A Small 2D Game](a-small-2d-game.md#the-frame).

## Run the project

Launch the game directly. The first run resolves dependencies in the new package and creates its own `Cargo.lock`.

```bash
cargo run --manifest-path ../my-game/Cargo.toml -- ../my-game/Trail
```

Expect a cube resting on the ground or a single character near the centre of the window. Close the game. Open Trail in the editor and press **F5**. Compare the image with the direct launch. Press **Shift+F1** to return input to the editor, move the object slightly in the Inspector, then stop with **Shift+F5**. With the default preferences the edit stays. Save and reopen the project to check persistence.

If the image is empty, check the [scene and asset paths](../reference/troubleshooting.md#missing-assets). Once both launches agree, [package the game](../shipping/package.md).
