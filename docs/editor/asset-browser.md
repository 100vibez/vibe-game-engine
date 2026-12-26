# Asset Browser

The Assets pane shows the files in the open project's content folder, which is `Content/` in a project made by the editor.

When you open a project, the editor scans its content folders. It creates a missing `.vmeta` file beside each recognised asset. For `Content/Textures/wood.png` that is `Content/Textures/wood.png.vmeta`.

Keep the `.vmeta` with the asset when copying a project. The editor leaves the existing file, with its GUID and import settings, unchanged, unless another asset has the same GUID.

The GUID in the `.vmeta` is the identity of the asset. A scene can [name the asset by it](../rendering/basics.md#naming-an-asset-by-its-identity), and then finds it after a move. So keep these files in version control, also those of content that you do not keep there. Use [Duplicate](#duplicate) to copy an asset. When you copy one outside the editor, leave out its `.vmeta`. If you copied both, the editor gives the copy a GUID of its own and says so in the Console. The file that the open project already knew keeps the GUID, or the one whose path your scenes name. If that does not tell them apart, an error in the Console names both files: remove the `.vmeta` of the copy and open the project again.

## What is listed

On the left is a tree of the folders. On the right is a grid with the folders and files of the folder chosen in the tree, and above the grid a line with its path, such as "Content / Textures".

A link to a file or a folder is shown like the file or the folder. The editor makes the `.vmeta` files in a linked folder too, also when it is outside the project. It leaves out folders that hold the project, and folders that a program marks as its cache with a `CACHEDIR.TAG`.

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

Hover over a shortened name in the folder tree or Tab to the row to read the full name. Press Escape to dismiss it.

## Inspect a file

Select a file in Grid or List, even before opening a scene. The Inspector shows its name, kind and path. These details are read-only.

- For a model, check the studio picture, triangle count across all placements, material slots and import scale. The scale of 1× preserves the transforms in the file. Some primitive types have no reliable triangle count.
- For a PNG or JPEG, check the whole picture, original pixel dimensions and colour space metadata. An unspecified setting means the sidecar has no recorded choice. The use of the picture determines its effective colour interpretation.
- For WAV and Ogg Vorbis, check the duration and choose **Play** to listen. Choose **Stop** to interrupt it. Changing selection, refreshing, switching projects or entering game Play also stops the preview. If output is unavailable, the duration remains visible and you can try again.

After replacing or repairing a file outside the editor, choose **Refresh** to reload it and its dependencies.

## Import

Choose the destination folder in the Assets pane. Click **Import** and select files, or drop files from the file manager onto the editor window. The editor copies them into the folder and selects the first imported file. If a name is taken it adds a number. For a `.gltf` model with external buffers or images, it copies the model and its companion files into a folder of their own.

## Browsing

| Input | Action |
|---|---|
| Click a folder in the tree | Show it in the grid |
| Click a folder's arrow in the tree | Show or hide its subfolders |
| Double-click a folder in the grid | Show that folder |
| Click a file, or Tab to it and press Enter or Space | Select it and inspect it without opening it |
| Double-click a scene | Open it, or switch to its tab if it is open |
| Click the empty space of the grid | Select no file |
| **Refresh** | Read the content folder again |

## Search and filters

Type in the search field. The grid then shows the files of the whole content folder whose path contains the text. Upper and lower case are treated the same. **Clear** empties the field.

Choose a kind from the filter menu to limit the grid, or **All kinds** to clear the filter. Search and filter can be combined. The line above the grid says how many files were found.

## Make a folder

Right-click a folder, in the grid, the list or the tree, or the empty space, and choose **New Folder...**. The dialog says in which folder the new one will be made, and proposes a name. Press Enter to make it. The pane then shows the new folder, so that you can import files or drop them there.

The name follows the same rules as that of a [renamed file](#rename-and-move), and the dialog says what is wrong with it. You can make folders while a game plays.

Git keeps no empty folder: others get it only when a file is in it.

## Rename and move

- **Rename**: select an asset and press F2, or choose Rename in its menu. The ending of the file stays.
- **Move**: drag an asset onto a folder, in the grid or the list, in the tree, or in the path above the grid.

The `.vmeta` goes with the file, so scenes that name the asset by its identity still find it. No scene is written. A scene that is open stays open, with its unsaved changes and its undo history. The start scene in the project file gets the new path.

A `.gltf` model that moves to another folder takes along the buffers and pictures under its folder that no other model uses. Links in models are changed where a file moved. The dialog and the Console say which files came along and which models changed.

What names the file **by its path** does not find it afterwards. The editor shows a list of these places first, and you choose whether to go on:

- scenes that were not saved since the editor names assets by identity. Open and save them first, or [convert all scenes at once](../rendering/basics.md#naming-an-asset-by-its-identity);
- descriptions of assets, such as the picture of a `.vsheet`, and settings;
- the code of your game.

The editor looks in the content folders and in the source folder of the project. In a scene it finds the path in any spelling. In code, settings and descriptions (`.rs`, `.toml`, `.json`, `.ron`, `.vsheet`, `.vsound`, `.vsurface`, `.vtiles`) it finds a path that stands whole between quotes, with `/`, from the project folder or from the content folder. It does not find a path that the code puts together, one from the folder of a source file, as in `include_bytes!`, or one in another file or folder, such as `Config` or `Plugins`.

A move is refused while a game plays, and while a save, an import or a build runs. It is refused too when a file with the new name exists. The name of another file in other capital and small letters counts as the same, since some systems do not tell them apart. You can change the letters of the file itself, as from `hero.png` to `Hero.png`. Characters and names that Windows does not allow are refused on every system.

When a file cannot be written, the editor puts back what it changed. If a file cannot go back either, the Console says where each file is. It can then be that an asset is in one folder and its `.vmeta` in the other. Put the `.vmeta` beside the asset, with the name of the asset before `.vmeta`, before the next move, import or start of the editor. If one of these came first, the asset has a new `.vmeta` with a new identity, and scenes do not find it: delete the new `.vmeta`, put the old one in its place, and start the editor again. If the editor crashes in the middle of a move, nothing is put back.

## Duplicate

Select an asset and press Ctrl+D (Cmd+D on macOS), or choose **Duplicate** in its menu. The copy of `rock.png` is `rock 2.png` in the same folder. It is selected, so press F2 to give it another name.

The copy is a new asset. It has the import settings of the original and an identity of its own, so scenes go on showing the original.

The copy of a glTF model uses the same buffers and pictures as the original. Change such a picture and both models change. When you move one of the models to another folder, the files that both use stay where they are.

A scene is copied as it was last saved. Save it first if the copy should have your latest changes.

## Delete

Select an asset and press Delete or Backspace, or choose **Delete...** in its menu. The editor asks first and lists what uses the file: scenes, models, descriptions, settings and the code of your game. It finds uses by the identity of the asset and by its path, in the same files as for [a move](#rename-and-move). What it lists will not find the file afterwards.

The file goes to the trash of your system together with its `.vmeta`. With a glTF model go the buffers and pictures under its folder that nothing else uses.

To bring an asset back, restore the file **and its `.vmeta`** from the trash, then choose **Refresh** in the pane. Without the `.vmeta` the file is a new asset, and scenes do not find it. While the project is open, [Undo](#undo-and-redo) does it for you.

Close a scene before you delete it. While a game plays, and while a save, an import or a build runs, nothing can be deleted.

On Linux a file on another disk goes to the trash of that disk. If the editor cannot make one there, the file stays and the editor says so. On Windows the editor cannot delete files yet: use the file manager, and delete the `.vmeta` too.

## Undo and redo

After a click in the Assets pane, Ctrl+Z takes back the last rename, move, new folder, copy or deletion, and Ctrl+Y does it again (Cmd+Z and Cmd+Y on macOS). After a click in another pane the same keys are for the [active scene](entity-operations.md#undo-and-redo). The **Edit** menu says what each of them would do, such as "Undo Rename brick.png".

An asset keeps its identity, so scenes find it after Undo and Redo. The editor keeps the last 50 steps while the project is open. An import is no step: delete the file instead.

A step that cannot go says why, and changes nothing. That is so when another file has taken the place, when a file of the step is gone or is another asset, when a new folder has files in it, when a scene or your code names the file and would not find it, and while a game plays. You can try again after you have changed that. When the trash was emptied, a deleted file cannot come back.

## Context menu

| Right click on | Items |
|---|---|
| A scene | Open, Rename, Duplicate, Delete, Copy Path, Show in File Manager |
| A folder | Open, New Folder, Copy Path, Show in File Manager |
| Another asset | Rename, Duplicate, Delete, Copy Path, Show in File Manager |
| Another file | Copy Path, Show in File Manager |
| The empty space | New Folder, Refresh, Show in File Manager |

Copy Path puts the full path on the system clipboard. Show in File Manager opens the folder in the system's file manager.

## Dropping assets into the viewport

Drag a model or a scene from the grid and release it over the viewport. The viewport takes no other files.

| File | Result |
|---|---|
| Scene | Opens the scene in a new tab |
| `.gltf`, `.glb` | Adds an entity to the active scene |

The entity for a model is named after the file. In [2D mode](user-interface.md#2d-mode), it lands at Z = 0 under the pointer. In 3D, the model's origin lands on the nearest visible mesh under the pointer. You can drop onto a locked wall. If the origin is in the middle of the model, part of it may end up inside the wall.

Use [Surface alignment](entity-operations.md#placing-on-a-surface) to turn the model as you drop it. One Undo removes it. Where there is no mesh, the origin lands on the ground (Y = 0) if the ray reaches it less than 100 units ahead. Otherwise the model goes 5 units along the ray without turning.

During Play in the viewport, give the editor the input first. The game must show a camera view. The editor keeps the ray at release and waits for the game's latest positions, so a moving target may have shifted. You can give the game back the input while waiting. A second drop replaces the first. Switching or restarting scenes, stopping or waiting two seconds without a reply cancels the drop. Check the Console for the reason.

The viewport draws the model as a game does. The entity gets one component, which names the file by its [identity](../rendering/basics.md#naming-an-asset-by-its-identity), so it is still found after a move. The path is there for people to read:

```json
"Mesh": { "source": { "Asset": "asset://guid/550e8400-e29b-41d4-a716-446655440000?path=Content/Models/robot.glb" } }
```

Choose the file from the list of a field in the Inspector, or drag it from the Assets pane onto the field. A field that takes the kind of file gets an outline while you hold it there.

The Inspector shows the path that the file has now. A file with no `.vmeta` beside it is named by its path until you save the scene.

It gets no `Material`, so the model is drawn with the materials of its file. A game finds the file when it is started in the project folder. See [Scenes in a game](projects-and-scenes.md#scenes-in-a-game).

## Thumbnails

The tile of an image shows a small picture of it. Pictures are prepared in the background and appear a little after the tile does. They are kept in the project's `.vibe/Cache/thumbnails/` folder.

The tile of a model shows a small picture of the model, seen from the front right. The file is read in the background, so the picture of a large model can take some seconds. Model pictures are kept in the same folder.

A scene shows the last saved view from its active camera in a square. Editing without saving or moving the editor camera leaves the picture unchanged. The editor uses the same picture in Grid and List. Hover over the file or focus it to see why a picture is unavailable, for example when there is no active camera.

Until a picture is available the file keeps its kind icon. With no GPU, models and scenes need a current cached picture. Folders and other file kinds keep their icons.

## Known limitations

- Folders cannot be renamed, moved or deleted, and files that are no assets neither. Use the file manager for these.
- On Windows the pane cannot delete files.
- **The list is not kept up to date.** It is read when a project is opened and on Refresh. Files added in another program do not appear until then.
- Only the project's first content folder is shown.
- Models cannot be dropped when no scene is open.
