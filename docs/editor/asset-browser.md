# Asset Browser

The Assets pane shows the files in the open project's content folder, which is `Content/` in a project made by the editor. Without a project it says "No project is open".

## What is listed

On the left is a tree of the folders. On the right is a grid with the folders and files of the folder chosen in the tree, and above the grid a line with its path, such as "Content / Textures".

Files of every type are listed. Names that start with a dot and the asset registry's `.vmeta` files are not.

| Extension | Kind | Filter |
|---|---|---|
| `.gltf`, `.glb` | Model | Meshes |
| `.png`, `.jpg`, `.jpeg` | Image | Textures |
| `.json`, `.vibe` | Scene | Scenes |
| Anything else | File | Other |

Folders come first, then files, each sorted by name.

## Browsing

| Input | Action |
|---|---|
| Click a folder in the tree | Show it in the grid |
| Click a folder's arrow in the tree | Show or hide its subfolders |
| Double-click a folder in the grid | Show that folder |
| Click a file | Select it. The Inspector shows its path |
| Double-click a scene | Open it, or switch to its tab if it is open |
| Click the empty space of the grid | Select no file |
| **Refresh** | Read the content folder again |

## Search and filters

Type in the search field. The grid then shows the files of the whole content folder whose path contains the text. Upper and lower case are treated the same. **Clear** empties the field.

The buttons **All**, **Meshes**, **Textures**, **Scenes** and **Other** limit the grid to one kind of file. Search and filter can be combined. The line above the grid says how many files were found.

## Context menu

| Right click on | Items |
|---|---|
| A scene or a folder | Open, Copy Path, Show in File Manager |
| Another file | Copy Path, Show in File Manager |
| The empty space | Refresh, Show in File Manager |

Copy Path puts the full path on the system clipboard. Show in File Manager opens the folder in the system's file manager.

## Dropping assets into the viewport

Drag a model or a scene from the grid and release it over the viewport. Folders, images and other files cannot be dragged.

| File | Result |
|---|---|
| Scene | Opens the scene in a new tab |
| `.gltf`, `.glb` | Adds an entity to the active scene |

The entity for a model is named after the file. It is placed where the pointer meets the ground plane (Y = 0), or 5 units in front of the camera if it does not meet it within 100 units. The action can be undone. In play mode nothing is added.

The model itself is not loaded. The entity is drawn as a blue cube, and it gets two components:

```json
"Mesh": { "path": "<full path of the file>" },
"Material": { "color": [0.2, 0.6, 0.8, 1.0] }
```

The runtime does not read these. It expects `source` in a `Mesh` and `base_color` in a `Material`, so a game draws a white cube for this entity. See [Scenes in a game](scene-management.md#scenes-in-a-game).

## Thumbnails

The tile of an image shows a small picture of it. Pictures are prepared in the background and appear a little after the tile does. They are kept in the project's `.vibe/Cache/thumbnails/` folder.

Folders, models, scenes and other files show a square that names their kind.

## Known limitations

- **No file operations.** Files cannot be created, renamed, moved, deleted or imported from the pane.
- **The list is not kept up to date.** It is read when a project is opened and on Refresh. Files added in another program do not appear until then.
- **Every `.json` file counts as a scene.** Opening one that is not a scene shows an error in the Console.
- **The mesh path is the full path of the file**, not a path inside the project. A scene with a dropped model refers to a location on your machine.
- Only the project's first content folder is shown.
- Models have no picture.
- Models cannot be dropped when no scene is open.
