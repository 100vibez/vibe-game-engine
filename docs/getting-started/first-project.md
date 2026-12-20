# Your first project

Build a small game that runs from an editor project and from a packaged folder. Choose a cube in a 3D scene or a 2D character drawn from a sprite sheet. Both use the same Rust launcher.

## Before you start

Install the [development prerequisites](quick-start.md#what-you-need). The editor creates the game package for you. The examples below put a project named `Trail` beside the engine checkout. If you choose another location, substitute your project path.

Run the commands from the engine repository root. Start the editor.

```bash
cargo run --locked -p vibe-editor
```

> Only open projects you trust. When a project names a game package, the editor can build it and run its code before you press Play.

Choose **New Project**. Select the directory containing the engine checkout as the location and enter **Trail** as the project name. Use **Sun and Sky** for 3D or **Empty** for 2D. Click **Create**.

```text
Trail/
  Trail.vproject
  Config/Rendering.json
  Content/Scenes/Main.vscene
  Source/Cargo.toml
  Source/src/main.rs
```

Press **F5**. The first run may download dependencies and compile the game. Check progress in the Console. Sun and Sky shows the floor under a sky. Empty has no objects or camera, so a blank frame is expected. Stop with **Shift+F5**. You can already [build a standalone copy](../shipping/package.md#an-editor-project).

Continue to [the 3D scene](#make-the-3d-scene) or [the 2D scene](#make-the-2d-scene). The next section is only for older projects.

## Connect the game

**Skip this section if your project already names a program in `[game]`.** New projects name `vibe-game` in `Source/Cargo.toml`. Opening an older project preserves its files.

For a project with no program, close the editor and save your scenes when asked. Do not use **Save Project** first: it writes the editor's copy of the project file. Create the [external Cargo package](quick-start.md#a-scene-in-code) named `my-game` beside the engine checkout. This example puts `Trail` and `my-game` side by side. If `Trail` is inside `my-game`, use `manifest = "../Cargo.toml"` instead.

Append this section to the existing `Trail/Trail.vproject` file. The package name must match `[package].name` in the Cargo manifest. The manifest path starts in the folder containing the project file.

```toml
[game]
package = "my-game"
manifest = "../my-game/Cargo.toml"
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
    let game = Game::new().project(project);
    game.run();
}
```

The editor passes the project folder as the first argument. A standalone build can find the project beside its executable. Keeping `Game::project` and `Game::run` in this path also lets the editor ask the game to build packs with its own component types. See the [demo launcher](https://github.com/100vibez/vibe-game-engine/blob/develop/demo/game/src/main.rs) and [project lookup](https://github.com/100vibez/vibe-game-engine/blob/develop/demo/game/src/lib.rs) for a larger example.

## Make the 3D scene

1. Open Trail if it is closed. Click **+** in the Hierarchy and choose **Cube**.
2. Select the cube. Under **Transform** in the Inspector, click the **Y** number on the **Position** row, type `0.5` and press Enter. The bottom of the cube should meet the floor.
3. Save with Ctrl+S or Cmd+S on macOS. Leave the start scene at `Scenes/Main.vscene`.
4. [Run the project](#run-the-project) to check the static scene, or [add a timing game](#give-the-scene-a-game-loop). The game looks through the scene camera. Orbiting the editor camera alone does not change this view.

## Give the scene a game loop

Try a timing game with the 3D scene above. A cube travels from left to right. Press Space as it crosses the centre. The editor owns the stage and the program owns each round.

1. In the Hierarchy [rename the cube](../editor/entity-operations.md#renaming) to `Runner`. Keep its Y at 0.5.
2. Click **+** in the Hierarchy and choose **Empty Entity**. Select the new row and rename it to `Status`. Use each name only once.
3. With `Status` selected, click **Add Component** in the Inspector. Search for `text` and choose **Text On Screen**. Leave the text blank. The game fills in this component, called `TextOnScreen` in Rust, when it starts.
4. Under **Text On Screen**, keep **Place** at **Top Left**. Set both **Offset** values to `0`. During Play, the input indicator sits above the game picture. If the editor’s tools cover your message, give control back to the game.
5. Save the scene and close the editor. Open `Trail/Source/src/main.rs` (or `my-game/src/main.rs` for the older launcher). Change `let game = Game::new().project(project);` to `let game = Game::new().project(project).plugin(Race);`.
6. Append the following code to the same `src/main.rs`. The plugin finds the objects you placed by name. Calling `scene_document` here would replace the scene chosen by the project.

```rust,no_run
use vibe_engine::prelude::*;

#[derive(Default)]
struct Round {
    elapsed: f32,
    result: Option<&'static str>,
}
resource!(Round);

struct Race;

impl Plugin for Race {
    fn build(&self, app: &mut App) {
        app.insert_resource(Round::default()).add_system(race);
    }
}

fn race(
    keys: Res<Keyboard>,
    time: Res<Time>,
    mut round: ResMut<Round>,
    mut objects: Query<(&Name, &mut Transform)>,
    mut labels: Query<(&Name, &mut TextOnScreen)>,
) {
    if keys.just_pressed(KeyCode::R) {
        *round = Round::default();
    }
    if round.result.is_none() {
        round.elapsed += time.delta_secs();
    }
    let x = round.elapsed.min(4.0) - 2.0;
    if round.result.is_none() {
        if keys.just_pressed(KeyCode::Space) {
            round.result = Some(if x.abs() <= 0.4 { "Hit!" } else { "Miss" });
        } else if round.elapsed >= 4.0 {
            round.result = Some("Time up");
        }
    }
    for (name, mut transform) in &mut objects {
        if name.as_str() == "Runner" {
            transform.position.x = x;
        }
    }
    for (name, mut label) in &mut labels {
        if name.as_str() == "Status" {
            label.text = match round.result {
                Some(result) => format!("{result}  |  R to retry"),
                None => "Press Space at the centre".to_owned(),
            };
        }
    }
}
```

Open the saved project and [start Play](../editor/projects-and-scenes.md#play-pause-and-stop). With the game receiving input, let four seconds pass to see **Time up**. Press R and immediately press Space for **Miss**. Press R again and wait two seconds before pressing Space for **Hit!**. R resets this game's resource. Restarting a scene during Play can preserve resources, so give your own game a way to reset them.

For a different game, keep the same launcher and change the systems. Use [keyboard input](../systems/input.md) for movement, [named scene entities](../scenes/scene-driven-games.md#game-logic) for the player and targets, and [Sun Sort](sun-sort.md#test-a-loss-and-a-win) for a repeatable win and loss test.

## Make the 2D scene

Use a fresh **Empty** project for this route. Copy one image from the checkout into the project. It is a 4 × 3 sheet with 16 × 24 pixel frames, as defined in [hero.vsheet](https://github.com/100vibez/vibe-game-engine/blob/develop/examples/sprite-game/assets/sprites/hero.vsheet). No download is needed.

```bash
cp examples/sprite-game/assets/sprites/hero.png ../Trail/Content/hero.png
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

Launch the game directly. For the older external package, replace `../Trail/Source/Cargo.toml` with `../my-game/Cargo.toml`.

```bash
cargo run --manifest-path ../Trail/Source/Cargo.toml -- ../Trail
```

Look for a cube on the ground, the moving Runner and its status text, or the 2D character, depending on the route you chose. Close the game. Open Trail in the editor and press **F5**. Compare the image with the direct launch. Press **Shift+F1** to return input to the editor, move the object slightly in the Inspector (change Y for Runner because the game sets X every frame), then stop with **Shift+F5**. With the default preferences the edit stays. Save and reopen the project to check persistence.

If the image is empty, check the [scene and asset paths](../reference/troubleshooting.md#missing-assets). Once both launches agree, [package the game](../shipping/package.md).
