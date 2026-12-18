# Getting Started with the Editor

## Requirements

- A Rust toolchain installed with [rustup](https://rustup.rs). The repository's `rust-toolchain.toml` selects the stable channel.
- A GPU that `wgpu` supports (Vulkan, Metal or DirectX 12).
- A display. The editor has no headless mode.

## Running the editor

The editor is a native program. Start it from the root of the repository:

```bash
cargo run -p vibe-editor
```

Add `--release` for an optimised build.

The editor writes its log to the terminal, at level `info` by default. Set `RUST_LOG` to change the level:

```bash
RUST_LOG=debug cargo run -p vibe-editor
```

## First launch

On first launch the [project browser](projects-and-scenes.md#the-project-browser) fills the window. Choose **New Project**, give it a name and a location, leave **Sun and Sky** selected and click **Create**. The editor opens the saved start scene, `Content/Scenes/Main.vscene`.

> Open only projects you trust. By default the editor can [build and run project code](projects-and-scenes.md#building-in-the-background) before you press Play.

## A first scene

1. Choose **Entity > Create Empty**. A marker appears at the origin and a row appears in the Hierarchy.
2. Click the marker in the viewport, or its row in the Hierarchy, to select it.
3. Drag the red, green or blue arrow to move it. With the pointer over the viewport, press E for the Rotate tool and R for the Scale tool.
4. Press Ctrl+S (Cmd+S on macOS). This updates `Main.vscene`. For an untitled scene, the first save asks for a filename.

To move the camera, hold Alt and drag in the viewport with the left button (orbit), the middle button (pan) or the right button (zoom). The scroll wheel also zooms.

## From a saved scene to a game

A new project can save and display a scene right away. **Play** needs a game program to run your rules. Without one, the viewport can say **Playing** even though the game never started. Check the [Console warning and inactive Build button](../reference/troubleshooting.md#playing-but-nothing-moves). Press Shift+F5 to stop. Neither template creates a Rust program or provides a visual editor for gameplay logic.

1. Save your scene and close the editor. Keep the project you made.
2. Follow [Connect the game](../getting-started/first-project.md#connect-the-game) to add a launcher. If you already created the project elsewhere, the manifest path starts in the folder containing the `.vproject` file.
3. [Give the scene a game loop](../getting-started/first-project.md#give-the-scene-a-game-loop) and reopen the project. Test the controls in Play, then [build and launch a standalone copy](../shipping/package.md#an-editor-project).

## Settings

The editor stores its preferences in a JSON file:

| Platform | Path |
|---|---|
| Linux | `~/.config/vibe-editor/preferences.json` |
| macOS | `~/Library/Application Support/vibe-editor/preferences.json` |
| Windows | `%APPDATA%\vibe-editor\preferences.json` |

The window size, the arrangement of the panes, the recent scene files and the last project are saved there. The list of recent projects is in `recent_projects.json` in the same folder.

There is no preferences dialog. These two settings are changed by editing the file while the editor is closed. **Settings > Autosave Every** also sets the second one, to 1, 5, 10 or 30 minutes:

| Setting | Default | Meaning |
|---|---|---|
| `project.auto_load_last_project` | `false` | Open the last project at startup instead of showing the project browser |
| `auto_save_interval_secs` | `300` | Seconds between two rounds of [autosave](projects-and-scenes.md#autosave) |

A saved arrangement of panes that cannot be used, for example one from another version of the editor, gives the default arrangement. The other preferences are kept.

## Known limitations

- The window position and maximised state are not restored.
- The arrangement of the panes is saved when the window closes, so a crash loses the changes made since the start. Which panes are hidden is not saved.

## Next steps

- [User Interface](user-interface.md)
- [Projects and Scenes](projects-and-scenes.md)
- [Entity Operations](entity-operations.md)
