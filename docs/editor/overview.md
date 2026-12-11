# Editor Overview

The Vibe Editor is a native desktop application for arranging the entities of a scene and saving them as a JSON scene file. It is the `vibe-editor` crate, built on `winit`, `wgpu` and [egui](https://github.com/emilk/egui), as decided in [ADR-0002](../decisions/ADR-0002-editor-ui-toolkit.md).

This guide describes what the editor does today. It is at an early stage: it can create, rename, move, copy and delete entities, change their values and save the result, and a game draws the shapes and models that it adds. Its Inspector adds lights, cameras, the sky, meshes and materials. It cannot yet show what a scene looks like in a game, run a scene, or add physics components.

The behaviour of the editor is stated by the [editor requirements](../requirements/catalog.md); each one names the test that checks it.

## What works

| Area | What you can do | Page |
|---|---|---|
| Starting | Run the editor, a first scene, the preferences file | [Getting Started](getting-started.md) |
| Window | Menus, scene tabs, five panes that can be docked, a status bar | [User Interface](user-interface.md) |
| Shortcuts | File, edit, tool and camera shortcuts | [Keyboard Shortcuts](keyboard-shortcuts.md) |
| Projects and scenes | Create or open a project; several scenes open in tabs; new, open, save, save as, close, autosave | [Projects and Scenes](projects-and-scenes.md) |
| Entities | Create, select, rename, reparent, copy, paste, delete; change values; undo and redo | [Entity Operations](entity-operations.md) |
| Transforms | Move, rotate and scale the selected entities along the X, Y or Z axis of the world or of the entity | [Entity Operations](entity-operations.md#transform-tools) |
| Assets | Browse the project's content folder with pictures of images and models, search it, open scenes, drop models into the viewport | [Asset Browser](asset-browser.md) |

## Known limitations

Each page has its own list. The most important ones are here.

### The viewport is a placeholder

- The viewport is drawn by the editor's own small renderer, not by the [engine renderer](../rendering/overview.md). Every entity is a cube with one flat colour. Meshes, materials, lights, shadows, cameras and the sky are not shown.
- A child entity is drawn at its place in the world, under its parents. An enabled child of a disabled parent is still drawn, although a game leaves it out.
- Only the first 256 enabled entities of a scene are drawn. There is no warning when a scene has more.

### What a scene made in the editor lacks

- The shapes Cube, Plane and Sphere and a dropped model are saved in the form that a game reads, and a game draws them. See [Scenes in a game](projects-and-scenes.md#scenes-in-a-game).
- The Inspector adds the components that a game reads: camera, lights, sky, mesh and material. It cannot add physics bodies, and it cannot change a value that is not a flag, a number, a text or a list of numbers, such as the shape of a mesh.

Such values have to be written in the JSON file by hand or by code. The editor keeps components that are already in a file.

### Other gaps

- Play, Pause and Stop do not run anything. Play takes a copy of the scene and Stop puts it back; in between the scene cannot be changed.
- Deleting or reparenting several entities is one undo step for each entity.
