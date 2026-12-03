# Editor Overview

The Vibe Editor is a native desktop application for arranging the entities of a scene and saving them as a JSON scene file. It is the `vibe-editor` crate, built on `winit`, `wgpu` and [egui](https://github.com/emilk/egui), as decided in [ADR-0002](../decisions/ADR-0002-editor-ui-toolkit.md).

This guide describes what the editor does today. It is at an early stage: it can create, rename, move, copy and delete entities, change their values and save the result, but it cannot yet show what a scene looks like in a game, run a scene, or create the components that the runtime draws.

The behaviour of the editor is stated by the [editor requirements](../requirements/catalog.md); each one names the test that checks it.

## What works

| Area | What you can do | Page |
|---|---|---|
| Starting | Run the editor, create or open a project | [Getting Started](getting-started.md) |
| Window | Menus, scene tabs, five panes that can be docked, a status bar | [User Interface](user-interface.md) |
| Shortcuts | File, edit, tool and camera shortcuts | [Keyboard Shortcuts](keyboard-shortcuts.md) |
| Scenes | Several scenes open in tabs; new, open, save, save as, close | [Scene Management](scene-management.md) |
| Entities | Create, select, rename, reparent, copy, paste, delete; change values; undo and redo | [Entity Operations](entity-operations.md) |
| Transforms | Move, rotate and scale one entity along the X, Y or Z axis | [Transform Tools](transform-tools.md) |
| Assets | Browse the project's content folder, search it, open scenes, drop models into the viewport | [Asset Browser](asset-browser.md) |

## Known limitations

Each page has its own list. The most important ones are here.

### The viewport is a placeholder

- The viewport is drawn by the editor's own small renderer, not by the [engine renderer](../rendering/overview.md). Every entity is a cube with one flat colour. Meshes, materials, lights, shadows, cameras and the sky are not shown.
- A child entity is drawn at its own position, as if it had no parent.
- Only the first 256 entities of a scene are drawn. There is no warning when a scene has more.

### Scenes made in the editor show nothing in a game

- The Create choices Cube, Sphere and Plane create an empty entity with that name. No mesh is attached.
- A model dropped into the viewport gets `Mesh` and `Material` components in a form that the runtime does not read.
- Components cannot be added or removed. The values of components that exist can be changed.

To get a scene that a game can draw, the components have to be written in the JSON file by hand or by code. The editor keeps components that are already in a file.

### Other gaps

- Play, Pause and Stop do not run anything. Play takes a copy of the scene and Stop puts it back; in between the scene cannot be changed.
- There is no autosave. The `auto_save` settings in the preferences file have no effect.
- Models have no picture in the Assets pane.
- Deleting or reparenting several entities is one undo step for each entity.
