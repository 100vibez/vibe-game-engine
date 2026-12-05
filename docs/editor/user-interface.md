# User Interface

From top to bottom the window has a menu bar, a row of scene tabs, an area with five panes, and a status bar.

By default the panes are arranged like this:

```text
┌───────────┬────────────────────────┬───────────┐
│           │        Viewport        │           │
│ Hierarchy ├────────────────────────┤ Inspector │
│           │   Assets │ Console     │           │
└───────────┴────────────────────────┴───────────┘
```

Assets and Console share one area as two tabs.

## Menus

An item that cannot act is shown disabled. An item with a [shortcut](keyboard-shortcuts.md) shows it at its right side.

### File

| Item | Action |
|---|---|
| New Project... | Shows the New Project dialog |
| Open Project... | Shows the project browser |
| Save Project | Saves every changed scene that already has a file, then the project file and the asset registry |
| New Scene | Adds an untitled scene in a new tab |
| Open Scene... | Opens a scene file in a new tab |
| Open Recent Scene | Up to ten scene files opened or saved last, newest first |
| Save Scene | Saves the active scene |
| Save Scene As... | Saves the active scene under a new name |
| Close Scene | Closes the active scene |
| Exit | Closes the editor |

See [Scene Management](scene-management.md) for how these behave.

### Edit

| Item | Action |
|---|---|
| Undo, Redo | Disabled when there is nothing to undo or redo |
| Copy, Paste | Copy the selected entities, paste them into the active scene |
| Duplicate | Copy followed by paste |
| Delete | Deletes the selected entities |
| Select All | Selects every entity in the active scene |
| Autosave | Turns [autosave](scene-management.md#autosave) on or off. Marked while it is on |
| Autosave Every | A submenu that sets the interval of autosave: 1, 5, 10 or 30 minutes. The interval in force is marked |

### Entity

| Item | Action |
|---|---|
| Create Empty | Adds an entity called "Empty" to the active scene |

See [Entity Operations](entity-operations.md).

### Window

| Item | Action |
|---|---|
| Hierarchy, Viewport, Inspector, Assets, Console | Hides the pane when it is shown, shows it when it is hidden. The item of a shown pane is marked |
| Layout | A submenu with three arrangements, see below. A choice shows every pane |
| Reset Layout | Shows every pane in the default arrangement |

The arrangements of **Window > Layout**:

| Arrangement | Panes |
|---|---|
| Standard | The default arrangement |
| Wide Viewport | The Viewport over the whole width; under it Hierarchy, the tabs Assets and Console, and Inspector |
| Debug | Hierarchy and Assets as tabs on the left, Inspector on the right; between them the Viewport above the Console, each half of the height |

The panes can be moved after a choice, and the arrangement is kept for the next start.

### Help

| Item | Action |
|---|---|
| About Vibe Editor | Writes the editor's version to the Console, and shows the Console if it is hidden |

## Scene tabs

There is one tab for each open scene, in the order the scenes were opened. The tab of the active scene is highlighted. A mark after the name shows that closing the scene would lose changes.

Click a tab to make its scene the active one. Click its close button to close the scene. In play mode the tabs are disabled.

## Panes

A pane can be dragged by its title to another place: next to another pane, or into the same area as another pane, where the two become tabs. Drag the border between two panes to resize them.

The arrangement is saved when the window closes and restored at the next start. A hidden pane gives its room to the others and comes back where it was.

## Viewport

The viewport shows the active scene from an orbit camera.

- A grid lies on the XZ plane, 100 units across, with a line every unit and a brighter line every 10 units. The X axis is red and the Z axis is blue.
- Each enabled entity is drawn as a cube, one unit wide before scaling. The colour is the `base_color` of the entity's `Material` component, and grey for an entity without one. A selected entity is drawn brighter.
- When no scene is open the viewport says "No scene is open".

### Toolbar

| Button | Action |
|---|---|
| Select, Move, Rotate, Scale | Choose the [transform tool](transform-tools.md). The active one is highlighted |
| Local | Makes the handles of the gizmo follow the [rotation of the entity](transform-tools.md#world-and-local-axes). Off at the start |
| Focus | Brings the selected entities into view. Disabled with nothing selected |
| Play, Pause, Stop | See [Play, Pause and Stop](scene-management.md#play-pause-and-stop) |

The text next to the buttons says "Editing", "Playing" or "Paused".

### Camera

| Input | Action |
|---|---|
| Alt + left drag | Orbit around the focus point |
| Alt + middle drag | Pan |
| Alt + right drag | Zoom |
| Scroll wheel | Zoom |
| F, or the Focus button | Make the centre of the selected entities the focus point, at a distance that shows all of them |
| Home, or Reset Camera in the context menu | Reset the camera |

F and Home work only while the pointer is over the viewport. Focus does not change the direction from which the camera looks. The distance to the focus point can be between 0.5 and 500 units. All scenes share one camera.

### Selecting

| Input | Action |
|---|---|
| Click a cube | Select that entity only |
| Click empty space | Clear the selection |
| Ctrl + click a cube (Cmd on macOS) | Add the entity to the selection or remove it |

A right click opens the context menu. On a cube that is not selected it selects that entity first.

| Where | Items of the context menu |
|---|---|
| A cube | Create, Duplicate, Copy, Paste, Delete, Focus on Selection, Reset Camera |
| Empty space | Create, Paste, Focus on Selection, Reset Camera |

A click with Alt held does not select. The test follows the cube as it is drawn, with the entity's position, rotation and scale. A disabled entity cannot be selected in the viewport.

## Hierarchy

The Hierarchy lists the entities of the active scene as a tree. Children are shown under their parent.

| Input | Action |
|---|---|
| Click | Select the entity |
| Ctrl + click (Cmd on macOS) | Add the entity to the selection or remove it |
| Shift + click | Select a range |
| Click the empty space under the rows | Clear the selection |
| Click the arrow | Show or hide the children |
| Double click | Rename the entity |
| Drag a row onto another row | Make the entity a child of that entity |
| Drag a row onto the empty space | Make the entity a root |
| Right click | Open the context menu |

A right click on a row that is not selected selects it first.

| Where | Items of the context menu |
|---|---|
| A row | Create, Rename, Duplicate, Copy, Paste, Delete |
| The empty space | Create, Paste |

Create offers Empty Entity, Cube, Plane and Sphere.

## Inspector

The Inspector shows the selected entity, and its values can be changed there:

| Section | Values |
|---|---|
| | Name, Enabled |
| Transform | Position, Rotation as X, Y and Z angles in degrees, Scale |
| One section for each component, in alphabetical order | The values stored in that component, and a **Remove** button that takes the component away |
| **Add Component** | A menu of the components that the entity does not have. See [Components](entity-operations.md#components) |

- A number is changed by dragging its field sideways, or by clicking it and typing. Enter or a click elsewhere applies a typed value; Escape leaves the value as it was.
- A flag is a checkbox, a text is a text field, and a list of numbers is a row of number fields. Any other value of a component is shown as text and cannot be changed.
- Each change is one undo step. One drag is one step, however long it lasts.

With nothing selected the pane says "Nothing is selected". With several entities selected it says how many. With a file selected in the Assets pane it shows the path of the file.

In play mode the fields are disabled.

## Assets

See [Asset Browser](asset-browser.md).

## Console

The Console lists the messages of the editor, one line each, as `[INFO]`, `[WARN]` or `[ERROR]` and the text: scenes created, opened, saved and closed, projects opened, and errors from those actions. It keeps the last 1000 messages.

- The **Info**, **Warn** and **Error** buttons each show or hide the lines of their level, and show how many lines of that level are kept.
- The search field shows only the lines whose message contains the text. Upper and lower case are treated the same.
- **Clear** empties the list.

While the list is scrolled to its end it follows new lines.

Most diagnostic output does not appear here. It goes to the terminal that the editor was started from.

## Status bar

| Field | Content |
|---|---|
| Selection | "none", the name of the selected entity, or the number of selected entities |
| Entities | Number of entities in the active scene |
| Camera | Camera position |

## Window title

The title is `Vibe Editor - <project> - <scene>`. A part that does not exist is left out. The scene name is followed by `*` while closing the scene would lose changes.

## Known limitations

- A pane cannot be detached into a window of its own.
- Which panes are hidden is not saved: at the next start every pane is shown.
- The Hierarchy cannot change the order of entities under one parent.
- The Inspector cannot change several entities together.
- The Console shows no time for a message.
- The viewport has the limits listed in the [overview](overview.md#the-viewport-is-a-placeholder).
