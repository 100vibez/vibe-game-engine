# Scene Management

A scene is one JSON file. It holds an id, a name and a list of entities. Each entity has an id, a name, an optional parent, a transform, an enabled flag, tags and components. See also [Scene Format](../architecture/scene-format.md).

Several scenes can be open at once. Each has a tab above the viewport, and its own selection, undo history and unsaved-changes flag.

Read [Known limitations](#known-limitations) before you rely on the editor for real work. Some actions lose changes.

## New scene

**File > New Scene** or Ctrl+N adds an empty scene in a new tab. It is called "Untitled Scene", then "Untitled Scene 2" and so on. A new scene counts as unsaved from the start.

## Opening a scene

| Way | Notes |
|---|---|
| **File > Open Scene...** or Ctrl+O | A file dialog. It starts in the project's `Content/Scenes` folder if there is one |
| **File > Open Recent** | The ten most recent scene files, as they were when the editor started |
| Double-click a scene in the Assets panel | |
| Drag a scene from the Assets panel onto the viewport | |

The scene opens in a new tab. If the file is already open, the editor switches to its tab. If the file cannot be read as a scene, the Console shows the error.

## Saving

| Action | Result |
|---|---|
| **File > Save Scene** or Ctrl+S | Writes the active scene to its file. An untitled scene gets the Save As dialog |
| **File > Save Scene As...** or Ctrl+Shift+S | A file dialog. The suggested name is `<scene name>.scene.json`, in `Content/Scenes` if a project is open |
| **File > Save Project** | Saves every changed scene that already has a file, then `vibe.project.toml` and the asset registry |

Saving sets the scene's name to the file name without `.json` and `.scene`. For example, `level1.scene.json` gives the name "level1".

Save Project skips untitled scenes. The Console then says how many scenes still need Save As.

Errors are written to the Console. There is no error dialog.

## Unsaved changes

A scene with unsaved changes has a dot after its name on the tab. The window title shows `*` after the name of the active scene.

Creating, pasting, deleting, moving, rotating or scaling an entity, and the Enabled checkbox, mark the scene as changed. So do undo and redo: undoing back to the saved state still leaves the scene marked as changed.

## Closing a scene

Click the close button on the tab. If the scene has unsaved changes, a dialog offers **Save**, **Don't Save** and **Cancel**.

Closing a scene discards its undo history.

## Autosave

Autosave is off by default. It can only be turned on in the [preferences file](getting-started.md#settings), with `auto_save` and `auto_save_interval_secs`.

When it is on, the editor saves the active scene to its own file if the scene has unsaved changes, has a file, and the interval has passed since the last save. In a session with no save yet, the first change is saved at once.

Scenes in other tabs and untitled scenes are not autosaved.

## Play, Pause and Stop

These toolbar buttons do not run the scene. No game systems, physics or scripts are started, and the viewport looks the same.

| Button | What happens |
|---|---|
| Play | Takes a snapshot of the active scene, its selection and the camera. The toolbar shows `[Playing]` |
| Pause | The toolbar shows `[Paused]` and the button becomes Resume. Nothing else changes |
| Stop | Puts the snapshot back and returns to `[Edit Mode]` |

The scene can still be edited after Play. Stop discards those edits.

## Scenes in a game

The runtime reads the same JSON format, but it does not understand what the editor writes today:

| The editor writes | The runtime expects | Result in a game |
|---|---|---|
| No components, for Create > Cube, Sphere and Plane | A `Mesh` component | Nothing is drawn |
| `"Mesh": {"path": "..."}` for a dropped model | `"Mesh": {"source": ...}` | The component is rejected with a warning |
| `"Material": {"color": [...]}` for a dropped model | `base_color` and the other [material](../rendering/materials.md) fields | The colour is ignored |

Components that are already in a scene file are kept unchanged when the editor saves it. A scene built in code or by hand can therefore be opened, rearranged and saved.

## Known limitations

### Actions that lose changes

- **Exit.** When a scene has unsaved changes, File > Exit and the window's close button show the Save / Don't Save / Cancel dialog. **Don't Save** shows the dialog again, so the editor never exits that way. **Save** saves the active scene, which may not be the one the dialog names. To exit, press Cancel, save each scene with a dot on its tab, and exit again. Untitled scenes must be saved to a file as well.
- **Closing a tab that is not active.** **Save** in the dialog saves the scene in the active tab and then closes the tab you clicked. Its changes are lost. Click a tab to make it active before you close it.
- **Save that does not happen.** If you choose **Save** for an untitled scene and then cancel the file dialog, or if writing the file fails, the tab still closes.
- **Stop.** The snapshot is put into the tab that is active when you press Stop. If you switched tabs after Play, the contents of that other scene are replaced. Stop also marks the scene as saved, even if it had unsaved changes before Play, so nothing warns you when you close it. Stop does not clear the undo history.
- **Save during Play.** The file gets the edited scene. Stop then restores the older state and shows it as saved.
- **Autosave** writes over the scene file. There is no separate autosave file and no backup, so the last manually saved state is gone. It also runs during Play.
- **Backspace and Delete** delete the selected entities while you type in the asset search box. See [Keyboard Shortcuts](keyboard-shortcuts.md#known-limitations).

### Other

- Ctrl+N asks about unsaved changes in the active scene, although that scene stays open.
- Opening a project or a scene never asks about unsaved changes, because nothing is closed.
- The Open Scene dialog lists `.json` files. To open a scene with another extension, choose "All Files".
- Any `.json` file is treated as a scene by the Assets panel.
- There is no "revert to saved" and no "close all".
