# User Interface

From top to bottom the window has a menu bar, a toolbar, an area with five panels, and a status bar.

In the Standard layout the panels are arranged like this:

```text
┌───────────┬────────────────────────┬───────────┐
│ Hierarchy │        Viewport        │           │
├───────────┤                        │ Inspector │
│  Assets   ├────────────────────────┤           │
│           │        Console         │           │
└───────────┴────────────────────────┴───────────┘
```

## Menus

### File

| Item | Action |
|---|---|
| New Project... | Opens the Create New Project dialog |
| Open Project... | Opens the Open Project dialog |
| Save Project | Saves every changed scene that already has a file, then the project file and the asset registry |
| New Scene | Adds an untitled scene in a new tab |
| Open Scene... | Opens a scene file in a new tab |
| Open Recent | Up to ten recently used scene files |
| Save Scene | Saves the active scene |
| Save Scene As... | Saves the active scene under a new name |
| Exit | Closes the editor |

See [Scene Management](scene-management.md) for how these behave.

### Edit

| Item | Action |
|---|---|
| Undo, Redo | Greyed out when there is nothing to undo or redo |
| Create > Empty Entity, Cube, Sphere, Plane | Adds an entity with that name |
| Copy, Paste | Copy the selected entities, paste them into the active scene |
| Duplicate | Copy followed by paste |
| Delete | Deletes the selected entities |
| Select All | Selects every entity in the active scene |

See [Entity Operations](entity-operations.md).

### Window

| Item | Action |
|---|---|
| Console | Shows or hides the contents of the Console panel |
| Inspector, Hierarchy, Asset Browser | Nothing |
| Layout > Standard, Wide Viewport, Debug | Switches to that layout |
| Reset Layout | Switches to the Standard layout |

### Help

| Item | Action |
|---|---|
| Documentation, GitHub Repository | Open a web page in the browser |
| About Vibe Editor | Writes one line to the Console |

## Toolbar

| Button | Action |
|---|---|
| Sel, Move, Rot, Scl | Choose the [transform tool](transform-tools.md). The active one is blue |
| Play, Pause, Stop | See [Play, Pause and Stop](scene-management.md#play-pause-and-stop) |

The text next to the buttons shows `[Edit Mode]`, `[Playing]` or `[Paused]`.

## Viewport

The viewport shows the active scene from an orbit camera.

- A grid lies on the XZ plane, 100 units across, with a line every unit and a brighter line every 10 units. The X axis is red and the Z axis is blue.
- Each enabled entity is drawn as a cube, one unit wide before scaling. The colour is grey, or the `color` value of the entity's `Material` component if it has one. A selected entity is drawn brighter.
- The name of the active tool is shown in the top left corner.
- When no scene is open the viewport is dimmed and shows "No Scene Loaded".

The bar above the viewport has one tab for each open scene. A dot after the name marks unsaved changes. Click a tab to switch to that scene, or its close button to close it.

### Camera

| Input | Action |
|---|---|
| Alt + left drag | Orbit around the focus point |
| Alt + middle drag | Pan |
| Alt + right drag | Zoom |
| Scroll wheel | Zoom |
| F | Move the focus point to the first selected entity, or to the origin when nothing is selected |
| Home | Reset the camera |

F and Home work only while the pointer is over the viewport. F does not change the distance to the focus point. The distance can be between 0.5 and 500 units. All scene tabs share one camera.

### Selecting

Click a cube to select its entity. Click empty space to clear the selection. A click with Alt held does not select.

The test uses a box around the entity's position that follows its scale but not its rotation. Disabled entities are not drawn but can still be clicked.

## Hierarchy

The Hierarchy lists the entities of the active scene as a tree. Children are shown under their parent, expanded.

| Input | Action |
|---|---|
| Click | Select the entity |
| Ctrl + click (Cmd on macOS) | Add the entity to the selection or remove it |
| Shift + click | Select a range |
| Click the arrow | Expand or collapse |
| Right click | Open the context menu |

## Inspector

The Inspector shows the selected entity:

| Section | Values |
|---|---|
| Entity | Name, Enabled |
| Transform | Position, Rotation as XYZ angles in degrees, Scale |
| One section for each component | The values stored in that component |

Click a section header to collapse or expand it.

With several entities selected it shows only how many. With an asset selected in the Assets panel it shows the asset's GUID, its path and its type.

Only the **Enabled** checkbox can be changed. See the limitations below.

## Assets

See [Asset Browser](asset-browser.md).

## Console

The Console lists messages from the editor with the time in UTC: scenes created, opened and saved, projects opened, and errors from those actions. It keeps the last 1000 messages.

The **All**, **Info**, **Warn** and **Error** buttons filter the list. **Clear** empties it.

Most diagnostic output does not appear here. It goes to the terminal that the editor was started from.

## Status bar

| Field | Content |
|---|---|
| Selection | "No selection", the name of the selected entity, or the number of selected entities |
| Entities | Number of entities in the active scene |
| Cam | Camera position |
| Frame time | Smoothed frame time in milliseconds, and frames per second |

## Context menus

A right click in the viewport or the Hierarchy opens a menu when a scene is open. The menu acts on the current selection, not on what is under the pointer.

| Where | Selection | Items |
|---|---|---|
| Viewport | None | Create > Empty Entity, Cube, Plane, Sphere |
| Viewport | Some | Focus, Duplicate, Delete, Copy |
| Hierarchy | None | Create, Paste |
| Hierarchy | Some | Create, Duplicate, Delete, Copy, Paste |

## Layouts

| Layout | Arrangement |
|---|---|
| Standard | Hierarchy above Assets on the left, Viewport above Console in the centre, Inspector on the right |
| Wide Viewport | Viewport on top, Hierarchy and Console below it, Inspector on the right |
| Debug | Hierarchy, Viewport and Inspector in a row, a large Console below |

Drag the border between two panels to resize them. The layout and the window size are saved when the editor closes.

## Known limitations

- **The Inspector is almost read-only.** Name, Position, Rotation, Scale and component values cannot be typed in. A checkbox in a component section changes on screen, but the change is not stored.
- **The Inspector can show old values.** It is not refreshed while the same entity stays selected. After a gizmo drag or an undo, click empty space and select the entity again to see the new values.
- **Duplicate in a context menu does nothing.** Use Edit > Duplicate.
- **Assets is unreachable in two layouts.** In Wide Viewport and Debug, Hierarchy and Assets share one area with two tabs. Clicking the Assets tab does nothing, so only the Hierarchy is shown.
- Panels cannot be moved, closed or detached.
- Hiding the Console leaves its area empty. The other panels do not grow.
- Open Recent is filled when the editor starts. Scenes opened or saved later appear after a restart.
- Selecting an entity in the viewport does not highlight its row in the Hierarchy.
- After Alt + right drag, the context menu opens when the button is released.
- A click on a context menu item in the viewport also counts as a click on the scene behind it, which usually clears the selection.
- A right click in the Assets panel does nothing.
- Help > Documentation and Help > GitHub Repository open pages under `github.com/paxsonsa/vibe-game-engine`, which is not the address of this repository.
- The viewport has the limits listed in the [overview](overview.md#the-viewport-is-a-placeholder).
