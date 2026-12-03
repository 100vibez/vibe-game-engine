# Editor Overview

The Vibe Editor is a native desktop application for arranging the entities of a scene and saving them as a JSON scene file. It is the `vibe-editor` crate, built on `winit`, `wgpu` and the engine's own `vibe-ui` toolkit.

This guide describes what the editor does today. It is at an early stage: it can create, move, copy and delete entities and save the result, but it cannot yet show what a scene looks like in a game, run a scene, or create the components that the runtime draws.

## The interface is moving to egui

The editor's interface is being rebuilt on [egui](https://github.com/emilk/egui), as decided in [ADR-0002](../decisions/ADR-0002-editor-ui-toolkit.md). Until every panel is ported there are two programs:

| Program | Start it with | State |
|---|---|---|
| `vibe-editor` | `cargo run -p vibe-editor` | The complete editor on `vibe-ui`. This guide describes it. |
| `vibe-editor-egui` | `cargo run -p vibe-editor --bin vibe-editor-egui` | The new editor on egui. What it has so far is listed below. |

`vibe-editor-egui` has:

- a menu bar with the File, Edit, Entity, Window and Help menus; the File menu opens and creates projects and opens and saves scenes with the system's file dialogs, and the Window menu shows and hides the panes;
- the keyboard shortcuts of the menu items, and the keys Q, W, E, R, F and Home over the viewport;
- a tab for each open scene, which makes it the active scene or closes it;
- a status bar with the selection, the number of entities and the camera position, and a window title that names the project and the active scene;
- panes that can be dragged and docked; the arrangement of the panes is saved when the window closes and restored at the next start;
- the viewport with its camera, a toolbar (the Select, Move, Rotate and Scale tools, Focus, and Play, Pause and Stop), selection with a click, and gizmos that move, rotate and scale the selected entity, each drag one undo step;
- the Hierarchy, which can also rename an entity and move it under another one;
- the Inspector, which changes the name, the Enabled flag, the transform and the component values (flags, numbers, texts and lists of numbers) of the selected entity, each change undoable;
- the Console, which filters its messages by level and by text;
- the Assets pane, which shows the open project's content folder as a folder tree and a grid with pictures of images, finds files by name and type, opens scenes and has a context menu; a model or scene dragged from it onto the viewport is added or opened.

It starts with an empty scene and the project browser, or with the last project when the preferences ask for it, and it asks before it closes scenes with unsaved changes.

Both use the same editor state, so a panel behaves the same once it is ported. When the last one is, `vibe-editor-egui` becomes `vibe-editor` and the old interface is removed.

## What works

| Area | What you can do | Page |
|---|---|---|
| Starting | Run the editor, create or open a project | [Getting Started](getting-started.md) |
| Window | Menus, toolbar, five panels, three layouts, a status bar | [User Interface](user-interface.md) |
| Shortcuts | File, edit, tool and camera shortcuts | [Keyboard Shortcuts](keyboard-shortcuts.md) |
| Scenes | Several scenes open in tabs; new, open, save, save as | [Scene Management](scene-management.md) |
| Entities | Create, select, copy, paste, delete; undo and redo | [Entity Operations](entity-operations.md) |
| Transforms | Move, rotate and scale one entity along the X, Y or Z axis | [Transform Tools](transform-tools.md) |
| Assets | Browse the project's content folder, search it, open scenes, drop models into the viewport | [Asset Browser](asset-browser.md) |

## Known limitations

Each page has its own list. The most important ones are here.

### The viewport is a placeholder

- The viewport is drawn by the editor's own small renderer, not by the [engine renderer](../rendering/overview.md). Every entity is a cube with one flat colour. Meshes, materials, lights, shadows, cameras and the sky are not shown.
- A child entity is drawn at its own position, as if it had no parent.
- Only the first 256 entities of a scene are drawn. There is no warning when a scene has more.

### Scenes made in the editor show nothing in a game

- Edit > Create > Cube, Sphere and Plane create an empty entity with that name. No mesh is attached.
- A model dropped into the viewport gets `Mesh` and `Material` components in a form that the runtime does not read.
- Components cannot be added, removed or edited.

To get a scene that a game can draw, the components have to be written in the JSON file by hand or by code. The editor keeps components that are already in a file.

### You can lose work

- **Exit with unsaved scenes.** "Don't Save" shows the dialog again instead of exiting. Save every scene before you exit.
- **Closing a tab.** "Save" in the dialog saves the scene in the active tab, which may not be the tab you are closing. If the save is cancelled or fails, the tab still closes.
- **Stop.** Stop puts the snapshot taken at Play into whichever tab is active, and marks that tab as saved.
- **Autosave**, when turned on, overwrites the scene file itself. There is no backup copy.
- **Backspace** deletes the selected entities even while you type in the asset search box.

See [Scene Management](scene-management.md#known-limitations) for the details.

### Other gaps

- Play, Pause and Stop do not run anything. Play takes a snapshot of the scene and Stop restores it.
- The Inspector shows values but only the Enabled checkbox can be changed. An entity cannot be renamed.
- Undo does not cover the Enabled checkbox.
- Several shortcuts shown in the menus do nothing or do something else. See [Keyboard Shortcuts](keyboard-shortcuts.md#shortcuts-shown-in-menus-that-do-not-work).
- Asset thumbnails are a single square of the image's average colour.
