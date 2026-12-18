# Editor Overview

The Vibe Editor is a native desktop application for arranging scenes, editing components and running a project’s game. Scenes are saved as [`.vscene` files](../scenes/scene-format.md). The editor uses the engine renderer with the project’s render settings.

Use the editor for the scene, camera, lights, objects and text. Write the rules for input, scoring and restarting in a Rust program. **New Project** creates the scene and a working Rust launcher. [Play the scene and add your own rules](getting-started.md#from-a-saved-scene-to-a-game). To try an existing game, open a trusted project such as the [demo](../getting-started/quick-start.md#the-demo-game).

## What works

| Area | What you can do | Page |
|---|---|---|
| Starting | Run the editor, a first scene, the preferences file | [Getting Started](getting-started.md) |
| Window | Menus, scene tabs, six panes that can be docked, a status bar | [User Interface](user-interface.md) |
| Shortcuts | File, edit, tool and camera shortcuts | [Keyboard Shortcuts](keyboard-shortcuts.md) |
| Projects and scenes | Create or open a project; several scenes open in tabs; new, open, save, save as, close, autosave | [Projects and Scenes](projects-and-scenes.md) |
| Entities | Create, select, rename, reparent, copy, paste, delete; change values; undo and redo | [Entity Operations](entity-operations.md) |
| Transforms | Move, rotate and scale the selected entities along the X, Y or Z axis of the world or of the entity | [Entity Operations](entity-operations.md#transform-tools) |
| Assets | Browse the project's content folder with pictures of images and models, search it, open scenes, drop models into the viewport | [Asset Browser](asset-browser.md) |
| Environment | Adjust sky, sun, ambient light, fog and exposure | [Environment](user-interface.md#environment) |
| 2D | Work in the XY plane and remember the view per scene | [2D mode](user-interface.md#2d-mode) |
| Play | Run the game in the Viewport, edit the scene and keep or undo edits | [Play, Pause and Stop](projects-and-scenes.md#play-pause-and-stop) |
| Build | Package the game and run the result | [Build and Run](projects-and-scenes.md#build-and-run) |

## Known limitations

### The viewport

During ordinary editing the Viewport shows the scene through the editor camera. Start Play to see the running game. Choosing **Play in a Window** locks scene edits until Stop. Some changed assets reach the game only on the next [Play](projects-and-scenes.md#play-pause-and-stop).

### Components

The Inspector can edit [components described by the game](entity-operations.md#components-of-the-game). Some values without a known type are read-only. See [Entity Operations](entity-operations.md#known-limitations).
