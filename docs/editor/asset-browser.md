# Asset Browser

The Assets panel shows the files in the open project's content folder, which is `Content/` in a project made by the editor. Without a project it shows "No project loaded".

## What is listed

Folders, and files with these extensions:

| Extension | Shown as | Filter |
|---|---|---|
| `.gltf`, `.glb` | Model | Meshes |
| `.png`, `.jpg`, `.jpeg` | Image | Textures |
| `.json`, `.vibe` | Scene | Scenes |

Other files are not listed. Neither are files and folders whose name starts with a dot.

Folders come first, then files, each in alphabetical order. The top-level folders start expanded.

When a project is opened, the editor scans the content folder for its asset registry and writes a `.vmeta` file next to each asset it registers. These files hold the asset's id. Keep them with the assets.

## Browsing

| Input | Action |
|---|---|
| Click a folder's arrow, or click the folder twice | Expand or collapse it |
| Click a file | Select it. The Inspector shows its GUID, path and type |
| Click the same file again | Open it, if it is a scene |
| Scroll wheel, or drag a scrollbar | Scroll |

## Search and filters

Click the search box and type. The list changes to a flat list of the files whose name or path contains the text. Upper and lower case are treated the same, and the matching part is highlighted. Press Escape or click **X** to clear the search.

The buttons **All**, **Meshes**, **Textures**, **Scenes** and **Other** limit the list to one kind of file. A filter other than All also switches to the flat list. Search and filter can be combined.

## Dropping assets into the viewport

Drag a file from the panel and release it over the viewport. A label with the file name follows the pointer. Over the viewport the label has a dot: green for files that can be dropped there, red for the others.

| File | Result |
|---|---|
| Scene | Opens the scene in a new tab |
| `.gltf`, `.glb` | Adds an entity to the active scene |
| Image | Nothing |

The entity for a model is named after the file. It is placed where the pointer meets the ground plane (Y = 0), or 5 units in front of the camera if it does not meet it within 100 units. The action can be undone.

The model itself is not loaded. The entity is drawn as a blue cube, and it gets two components:

```json
"Mesh": { "path": "<full path of the file>" },
"Material": { "color": [0.2, 0.6, 0.8, 1.0] }
```

The runtime does not read these. It expects `source` in a `Mesh` and `base_color` in a `Material`, so a game shows nothing for this entity. See [Scenes in a game](scene-management.md#scenes-in-a-game).

## Thumbnails

Images and models get a small square in place of the icon. The square has a single colour, the average colour of the image or of a rendering of the model. It is not a picture of the asset.

Thumbnails are prepared in the background and appear a little after the list does.

## Known limitations

- **No file operations.** Files cannot be created, renamed, moved, deleted or imported from the panel. A right click does nothing.
- **The list is not kept up to date.** It is read when a project is opened and after a scene is saved. Files added in another program do not appear until then.
- **A second click always opens.** The time between the two clicks is not checked. Clicking a selected scene again opens it, however long after the first click.
- **Every `.json` file counts as a scene.** Opening one that is not a scene shows an error in the Console.
- **The Other filter is always empty**, because files of other types are not listed.
- **Typing in the search box also triggers shortcuts.** Backspace deletes the selected entities. See [Keyboard Shortcuts](keyboard-shortcuts.md#known-limitations).
- **The mesh path is the full path of the file**, not a path inside the project. A scene with a dropped model refers to a location on your machine.
- Models cannot be dropped when no scene is open. Images cannot be dropped at all.
- In the Wide Viewport and Debug layouts the panel cannot be brought to the front. See [User Interface](user-interface.md#known-limitations).
