# Keyboard Shortcuts

This page lists every shortcut the editor responds to. The shortcut for switching input between the editor and the game can be changed in [preferences](getting-started.md#settings).

On macOS use Cmd where the tables say Ctrl.

A disabled menu item has no active shortcut. While a dialog is open, its [own shortcuts](#in-dialogs-and-text-fields) take priority over global commands.

## Anywhere

| Shortcut | Action |
|---|---|
| Ctrl+Shift+N | New project |
| Ctrl+Shift+O | Open a project |
| Ctrl+N | New scene |
| Ctrl+O | Open a scene file |
| Ctrl+S | Save the active scene |
| Ctrl+Shift+S | Save the active scene under a new name |
| Ctrl+Alt+S | Save the project: every changed scene and the project file |
| Ctrl+W | Close the active scene |
| Ctrl+Z | Undo in the active scene, or [of files](asset-browser.md#undo-and-redo) after a click in the Assets pane |
| Ctrl+Y or Ctrl+Shift+Z | Redo, for the same |
| Ctrl+C | Copy the selected entities |
| Ctrl+V | Paste |
| Ctrl+D | Duplicate the selected entities, or the asset selected in the Assets pane |
| Ctrl+A | Select every entity of the active scene |
| Delete or Backspace | Delete the selected entities, or ask whether to delete the asset selected in the Assets pane |
| `` ` `` (backquote) | Show or hide the Console |
| F5 | Play |
| Shift+F1 | Switch input between the game and editor during [Play in the Viewport](projects-and-scenes.md#play-pause-and-stop) (default) |
| Shift+F2 | Switch cameras during Viewport Play while the editor has input (default) |
| F6 | Pause or resume when no game program is running |
| F8 | Open Window > Viewport markers while editing, even away from the pane. On some Mac keyboards hold Fn too. |
| Shift+F5 | Stop |
| Ctrl+Shift+F5 | Restart the scene of the game in the Viewport |
| Cmd+Q (macOS only) | Quit the editor, after asking about unsaved changes |

While you type in a text field, only the project and scene shortcuts (the first eight) and Cmd+Q work. The other keys go to the text field.

## With the pointer over the viewport

| Shortcut | Action |
|---|---|
| Q | Select tool |
| W | Move tool |
| E | Rotate tool |
| R | Scale tool |
| F | Bring the selected entities into view |
| Home | Reset the camera |
| W, A, S, D with the right button held | Fly the camera forward, left, back and right |
| Q, E with the right button held | Fly the camera down and up |

These keys do nothing when the pointer is over another pane, or while you type in a text field.

## While the Hierarchy has the focus

The Hierarchy takes the focus with a click in it and keeps it until a click elsewhere.

| Shortcut | Action |
|---|---|
| F2 | Rename the selected entity |
| Down, Up | Select the next or the previous row |
| Right | Show the children of the selected row, or select its first child |
| Left | Hide the children of the selected row, or select its parent |
| Ctrl+F | Go to the search of the Hierarchy (also with the pointer over it) |
| Escape, in the search | Clear the search |

## Mouse

| Input | Where | Action |
|---|---|---|
| Left click | Viewport | Select an entity, or clear the selection |
| Ctrl + click | Viewport, Hierarchy | Add to or remove from the selection |
| Left drag on a gizmo handle | Viewport | Move, rotate or scale |
| Alt + left drag | Viewport | Orbit the camera |
| Alt + middle drag | Viewport | Pan the camera |
| Alt + right drag | Viewport | Zoom the camera |
| Right drag | Viewport | Turn the camera where it stands |
| Scroll wheel | Viewport | Zoom the camera; with the right button held, change the speed of flying |
| Ctrl + drag of a gizmo handle | Viewport | Snap, or do not snap while snapping is on |
| Click on the axis gizmo | Viewport | Look along an axis; on its centre, switch perspective and orthographic |
| Middle drag, right drag, Alt + left drag | Viewport in the 2D mode | Pan the camera in the plane |
| Scroll wheel, Alt + right drag | Viewport in the 2D mode | Zoom; the wheel around the point under the pointer |
| Left click | Hierarchy | Select the entity of the row; on the empty space under the rows, clear the selection |
| Shift + click | Hierarchy | Select a range |
| Click the arrow of a row | Hierarchy | Show or hide the children |
| Double click | Hierarchy | Rename the entity |
| Drag a row | Hierarchy | Onto the middle of another row: make the entity a child of that entity. Onto the top or the bottom of a row: put the entity before or after it, which a line shows. Onto the empty space: make it the last root |
| Click the eye of a row | Hierarchy | Hide the entity in the viewport, or show it; on a selected row, every selected entity |
| Click the lock of a row | Hierarchy | Keep a click in the viewport from selecting the entity, or allow it again; on a selected row, every selected entity |
| Drag a number field, its name or the letter of its axis | Inspector | Change the number by about a hundredth of its value per point |
| Shift + drag, Ctrl + drag (Cmd on macOS) | Inspector | Change the number ten times slower, or ten times faster |
| Right click | Hierarchy, Viewport, Assets | Context menu |
| Double click | Assets | Open a scene file or a folder |
| Drag | Assets to viewport | Open a scene, or add a model as an entity |

## In dialogs and text fields

| Where | Key | Action |
|---|---|---|
| Recent Projects | Ctrl+F | Focus the search field |
| Recent Projects | Up, Down, Home, End | Select a project |
| Recent Projects | Enter | Open the selected project |
| Recent Projects | Delete or Backspace outside text fields | Remove the entry from the list |
| Project browser | Escape | Cancel the dialog over an open project. The welcome window stays open |
| New Project | Enter | Create the project |
| New Project | Escape | Return to Recent Projects in the welcome window or cancel the dialog over an open project |
| The question about unsaved changes | Escape | Cancel |
| A name or a value being typed | Enter | Apply it |
| A name or a value being typed | Escape | Leave it as it was |
| A gizmo drag | Escape | Give up the drag: the entity goes back to where it was |

## Known limitations

- With nothing selected, F does nothing.
