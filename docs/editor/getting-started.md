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

The editor opens a window (1280 × 720 the first time) with one new, empty scene, and shows the **project browser**.

| Control | Result |
|---|---|
| A project in the list | Click it and press **Open**, or double-click it |
| **Open Other...** | Choose a folder that contains a `vibe.project.toml` file |
| **New Project...** | Shows the New Project dialog |
| **Cancel** or Escape | Closes the browser. The editor runs without a project |

The list holds the projects that were opened before, each with its folder and when it was last opened. Projects whose folder no longer exists are removed from it at startup.

When a project cannot be opened, the browser stays open and says why.

## Creating a project

In the **New Project** dialog, type a name and a location, or choose the location with **Browse...**, and press **Create** or Enter.

The editor creates a folder named after the project inside the location:

```text
<location>/<name>/
├── vibe.project.toml
├── Content/
│   └── Scenes/
└── Config/
```

It also creates folders for generated data, such as `.vibe/`. Then it opens the project with a new, empty, untitled scene.

The dialog stays open and says why when the name is empty, contains `/` or `\`, or is `.` or `..`, when the location is not a folder, or when the project folder already holds a project.

## A first scene

1. Choose **Entity > Create Empty**. A grey cube appears at the origin and a row appears in the Hierarchy.
2. Click the cube in the viewport, or its row in the Hierarchy, to select it.
3. Drag the red, green or blue arrow to move it. With the pointer over the viewport, press E for the Rotate tool and R for the Scale tool.
4. Press Ctrl+S (Cmd+S on macOS). The first save shows a file dialog in the project's `Content/Scenes` folder. The suggested name is the scene's name followed by `.scene.json`.

To move the camera, hold Alt and drag in the viewport with the left button (orbit), the middle button (pan) or the right button (zoom). The scroll wheel also zooms.

## Working without a project

If you cancel the project browser, scenes can still be created, opened and saved anywhere on disk. The Assets pane says "No project is open".

To open a project later, use **File > Open Project...**. Opening or creating a project closes the open scenes; the editor [asks first](scene-management.md#unsaved-changes) about scenes with unsaved changes.

## Settings

The editor stores its preferences in a JSON file:

| Platform | Path |
|---|---|
| Linux | `~/.config/vibe-editor/preferences.json` |
| macOS | `~/Library/Application Support/vibe-editor/preferences.json` |
| Windows | `%APPDATA%\vibe-editor\preferences.json` |

The window size, the arrangement of the panes, the recent scene files and the last project are saved there. The list of recent projects is in `recent_projects.json` in the same folder.

There is no preferences dialog. These two settings are changed by editing the file while the editor is closed. **Edit > Autosave Every** also sets the second one, to 1, 5, 10 or 30 minutes:

| Setting | Default | Meaning |
|---|---|---|
| `project.auto_load_last_project` | `false` | Open the last project at startup instead of showing the project browser |
| `auto_save_interval_secs` | `300` | Seconds between two rounds of [autosave](scene-management.md#autosave) |

A saved arrangement of panes that cannot be used, for example one from another version of the editor, gives the default arrangement. The other preferences are kept.

## Known limitations

- The window position and maximised state are not restored.
- The arrangement of the panes is saved when the window closes, so a crash loses the changes made since the start. Which panes are hidden is not saved.

## Next steps

- [User Interface](user-interface.md)
- [Scene Management](scene-management.md)
- [Entity Operations](entity-operations.md)
