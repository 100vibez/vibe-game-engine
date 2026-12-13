# Editor Overview

The Vibe Editor is a native desktop application for arranging the entities of a scene and saving them as a JSON scene file. It is the `vibe-editor` crate, built on `winit`, `wgpu` and [egui](https://github.com/emilk/egui), as decided in [ADR-0002](../decisions/ADR-0002-editor-ui-toolkit.md).

This guide describes what the editor does today. It is at an early stage: it can create, rename, move, copy and delete entities, change their values and save the result, and its viewport shows the scene as a game draws it. Its Inspector adds lights, cameras, the sky, meshes, materials, texts, physics components and the components of the game of the project. It cannot yet run a scene.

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

### The viewport

- The viewport draws with the default settings of the [engine renderer](../rendering/overview.md). A game that chooses others, such as another exposure or other effects, looks different.
- A model or picture file is read once. After a change by another program, the editor shows the old one until it is started again.
- Colliders are not drawn, and neither is what a camera of the scene sees.
- Nothing moves: animations, physics and scripts do not run.

### What a scene made in the editor lacks

- The shapes Cube, Plane and Sphere and a dropped model are saved in the form that a game reads, and a game draws them. See [Scenes in a game](projects-and-scenes.md#scenes-in-a-game).
- The Inspector adds the components that a game reads: camera, lights, sky, mesh, material, texts, rigid body and collider, and those that the game of the project describes ([Components of the game](entity-operations.md#components-of-the-game)). It cannot change a value of a component that nobody describes when it is not a flag, a number, a text or a list of numbers.

Such values have to be written in the JSON file by hand or by code. The editor keeps components that are already in a file.

### Other gaps

- Play runs the program of the game in a window of its own, when the project names it; the editor does not show the running game, and the game cannot be paused from the editor. Without a program, Play runs nothing.
- Deleting or reparenting several entities is one undo step for each entity.
