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

The editor opens a window (1280 × 720 the first time) and shows the **Open Project** dialog.

| Button | Result |
|---|---|
| A project in the list | Double-click it, or select it and press Enter, to open it |
| **Open Other...** | Choose a folder that contains a `vibe.project.toml` file |
| **New Project** | Opens the Create New Project dialog |
| **Cancel** | Closes the dialog. The editor runs without a project |

The list holds projects that were opened before. Projects whose `vibe.project.toml` no longer exists are removed from it at startup.

## Creating a project

In the **Create New Project** dialog, type a name and a location and press **Create** or Enter. Tab moves between the two fields. The name must not be empty.

The editor creates a folder named after the project inside the location:

```text
<location>/<name>/
├── vibe.project.toml
├── Content/
│   └── Scenes/
└── Config/
```

It also creates folders for generated data, such as `.vibe/`. Then it opens a new, empty, untitled scene.

If the folder already contains a `vibe.project.toml`, nothing is created and the Console shows an error.

## A first scene

1. Choose **Edit > Create > Empty Entity**. A grey cube appears at the origin and a row appears in the Hierarchy.
2. Click the cube in the viewport, or its row in the Hierarchy, to select it.
3. Drag the red, green or blue arrow to move it. With the pointer over the viewport, press E for the rotate tool and R for the scale tool.
4. Press Ctrl+S (Cmd+S on macOS). The first save opens a file dialog in the project's `Content/Scenes` folder. The suggested name is the scene's name followed by `.scene.json`.

To move the camera, hold Alt and drag in the viewport with the left button (orbit), the middle button (pan) or the right button (zoom). The scroll wheel also zooms.

## Working without a project

If you cancel the Open Project dialog, scenes can still be created, opened and saved anywhere on disk. The Assets panel shows "No project loaded", and nothing can be dropped into the viewport.

To open a project later, use **File > Open Project...**.

## Settings

The editor stores its preferences in a JSON file:

| Platform | Path |
|---|---|
| Linux | `~/.config/vibe-editor/preferences.json` |
| macOS | `~/Library/Application Support/vibe-editor/preferences.json` |
| Windows | `%APPDATA%\vibe-editor\preferences.json` |

The window size, the panel layout, the recent scene files and the last project are saved there. The list of recent projects is in `recent_projects.json` in the same folder.

There is no preferences dialog. Two settings can only be changed by editing the file while the editor is closed:

| Setting | Default | Meaning |
|---|---|---|
| `project.auto_load_last_project` | `false` | Open the last project at startup instead of showing the dialog |
| `auto_save`, `auto_save_interval_secs` | `false`, `300` | See [autosave](scene-management.md#autosave) |

## Known limitations

- The `theme`, `viewport_grid_visible` and `viewport_gizmo_size` settings in the preferences file have no effect.
- The window position and maximised state are not restored.
- Opening another project does not close the scenes that are open, and does not ask about unsaved changes.

## Next steps

- [User Interface](user-interface.md)
- [Scene Management](scene-management.md)
- [Entity Operations](entity-operations.md)
