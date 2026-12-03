# Entity Operations

An entity is one item in a scene. It has a name, a transform (position, rotation, scale), an enabled flag, an optional parent, and components stored as JSON.

All operations act on the active scene. One must be open: use File > New Scene first.

## Creating

| Way | Result |
|---|---|
| **Edit > Create > Empty Entity** | An entity called "New Entity" |
| **Edit > Create > Cube**, **Sphere**, **Plane** | An entity called "Cube", "Sphere" or "Plane" |
| Right click in the Hierarchy, or in the viewport with nothing selected, then **Create** | The same four choices |
| Drag a `.gltf` or `.glb` file from the Assets panel onto the viewport | See [Asset Browser](asset-browser.md#dropping-assets-into-the-viewport) |

A new entity is placed at the origin with no rotation, scale 1, no parent and no components. It is not selected automatically.

The four menu choices differ only in the name. Cube, Sphere and Plane do not attach a mesh. In the viewport every entity is a cube.

## Selecting

| Way | Result |
|---|---|
| Click a cube in the viewport | Selects that entity |
| Click empty space in the viewport | Clears the selection |
| Click a row in the Hierarchy | Selects that entity |
| Ctrl + click a row (Cmd on macOS) | Adds or removes that entity |
| Shift + click a row | Selects a range |
| **Edit > Select All** | Selects every entity in the scene |

Selected entities are drawn brighter. The status bar shows the name of the selected entity or the number selected.

Each scene tab keeps its own selection.

## Copy, paste and duplicate

| Action | How |
|---|---|
| Copy | Ctrl+C, Edit > Copy, or Copy in a context menu |
| Paste | Ctrl+V, Edit > Paste, or Paste in the Hierarchy context menu |
| Duplicate | Edit > Duplicate. It copies and then pastes |

Pasted entities get new ids and " (Copy)" after the name. They are moved one unit along X and one unit along Z, and become the selection.

A pasted entity keeps its parent only if the parent was copied with it. Otherwise it has no parent. Children are not copied unless they are selected too.

The clipboard belongs to the editor, not to the operating system. It is shared by all scene tabs, so entities can be copied from one scene to another. It is empty again after a restart.

## Deleting

Press Delete or Backspace, or use Edit > Delete or Delete in a context menu. All selected entities are deleted, together with their children.

## Enabling and disabling

Select one entity and click the **Enabled** checkbox in the Inspector. A disabled entity is not drawn in the viewport.

## Undo and redo

Ctrl+Z undoes and Ctrl+Y or Ctrl+Shift+Z redoes. Each scene has its own history of up to 100 steps.

| Action | Undo |
|---|---|
| Create an entity | Yes |
| Drop a model into the viewport | Yes |
| Paste, duplicate | Yes, one step for the whole paste |
| Delete | Yes, one step for each selected entity |
| Move, rotate or scale with a gizmo | Yes, but see below |
| Enabled checkbox | No |
| Play and Stop | No |

Gizmo drags on the same entity that follow one another are merged into one step. If you move an entity, then rotate it, then scale it, one undo puts back the transform it had before the first drag. A different action in between starts a new step.

## Parents and children

The Hierarchy shows children under their parent, and deleting a parent deletes its children.

The editor cannot make an entity the child of another, or change or remove a parent. Parent links exist only in scenes that were written elsewhere, and in copies pasted together with their parent.

## Known limitations

- **No rename.** The Inspector shows the name but it cannot be edited.
- **No component editing.** Components cannot be added, removed or changed. The Inspector only shows them.
- **Transform values cannot be typed.** Use the [gizmos](transform-tools.md).
- **Duplicate in a context menu does nothing.**
- **Context menus use the selection.** A right click does not select what is under the pointer. Delete and Copy act on everything that is selected.
- **Parents are ignored in the viewport.** A child is drawn, picked and moved at its own position values, as if it had no parent. Moving a parent does not move its children on screen.
- **Only the first 256 entities are drawn.** Disabled entities among the first 256 use up places. The rest can still be selected in the Hierarchy.
- Selecting in the viewport always replaces the selection. There is no box selection and no Ctrl + click in the viewport.
- The Inspector may show old transform values after a gizmo drag or an undo. See [User Interface](user-interface.md#known-limitations).
- Delete and Backspace also act while you type in the asset search box.
