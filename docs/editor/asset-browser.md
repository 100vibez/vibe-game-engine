# Asset Browser

The Assets pane shows the files in the open project's content folder, which is `Content/` in a project made by the editor.

When you open a project, the editor scans its content folders. It creates a missing `.vmeta` file beside each recognised asset. For `Content/Textures/wood.png`, the new `wood.png.vmeta` records `Textures/wood.png` as its `source_path`.

Keep the `.vmeta` with the asset when copying a project. The editor uses the asset's location in the new folder and leaves the existing file, including its GUID and import settings, unchanged. An older file can still contain an absolute path.

## What is listed

On the left is a tree of the folders. On the right is a grid with the folders and files of the folder chosen in the tree, and above the grid a line with its path, such as "Content / Textures".

The pane hides names beginning with a dot, `.vmeta` files and companion buffers of glTF models. The filter uses the filename extension. A listed kind does not guarantee that the game can decode the file.

| Extension | Kind | Filter |
|---|---|---|
| `.gltf`, `.glb` | Model | Models |
| `.png`, `.jpg`, `.jpeg` | Texture | Textures |
| `.hdr`, `.exr` | Sky | Skies |
| `.ogg`, `.wav`, `.mp3`, `.flac`, `.vsound` | Sound | Sounds |
| A name that ends in `.vscene` | Scene | Scenes |
| Anything else | File | Other |

The browser groups MP3 and FLAC files under Sound. For [playback in a game](../systems/audio.md), convert them to WAV or Ogg Vorbis before importing.

Folders come first, then files, each sorted by name. Switch between tiles and a list, or change the tile size. Click a folder in the path above the grid to return to it.

## Import

Choose the destination folder in the Assets pane. Click **Import** and select files, or drop files from the file manager onto the editor window. The editor copies them into the folder and selects the first imported file. If a name is taken it adds a number. For a `.gltf` model with external buffers or images, it copies the model and its companion files into a folder of their own.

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

Choose a kind from the filter menu to limit the grid, or **All kinds** to clear the filter. Search and filter can be combined. The line above the grid says how many files were found.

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

The entity for a model is named after the file. In [2D mode](user-interface.md#2d-mode), it lands at Z = 0 under the pointer. In 3D, the model's origin lands on the nearest visible mesh under the pointer. You can drop onto a locked wall. If the origin is in the middle of the model, part of it may end up inside the wall.

Use [Surface alignment](entity-operations.md#placing-on-a-surface) to turn the model as you drop it. One Undo removes it. Where there is no mesh, the origin lands on the ground (Y = 0) if the ray reaches it less than 100 units ahead. Otherwise the model goes 5 units along the ray without turning.

During Play in the viewport, give the editor the input first. The game must show a camera view. The editor keeps the ray at release and waits for the game's latest positions, so a moving target may have shifted. You can give the game back the input while waiting. A second drop replaces the first. Switching or restarting scenes, stopping or waiting two seconds without a reply cancels the drop. Check the Console for the reason.

The viewport draws the model as a game does. The entity gets one component, which names the file by its path from the project folder:

```json
"Mesh": { "source": { "Asset": "Content/Models/robot.glb" } }
```

It gets no `Material`, so the model is drawn with the materials of its file. A game finds the file when it is started in the project folder. See [Scenes in a game](projects-and-scenes.md#scenes-in-a-game).

## Thumbnails

The tile of an image shows a small picture of it. Pictures are prepared in the background and appear a little after the tile does. They are kept in the project's `.vibe/Cache/thumbnails/` folder.

The tile of a model shows a small picture of the model, seen from the front right. The file is read in the background, so the picture of a large model can take some seconds. Model pictures are kept in the same folder.

Folders, scenes and other files show a square that names their kind. So does a model until its picture is ready, and a model or image that cannot be read.

## Known limitations

- Use the file manager to move, rename or delete files.
- **The list is not kept up to date.** It is read when a project is opened and on Refresh. Files added in another program do not appear until then.
- Only the project's first content folder is shown.
- The picture of a model shows only the first part of the file's first mesh. A model made of several parts is shown by one of them.
- Models cannot be dropped when no scene is open.
