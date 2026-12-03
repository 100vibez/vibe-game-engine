# Keyboard Shortcuts

This page lists every shortcut the editor responds to. The shortcuts are fixed and cannot be changed.

On macOS use Cmd where the tables say Ctrl. Shortcuts are matched by key position, so on a non-QWERTY keyboard they are where the letters are on a QWERTY keyboard.

No shortcut works while a dialog is open.

## Anywhere

| Shortcut | Action |
|---|---|
| Ctrl+N | New scene |
| Ctrl+O | Open a scene file |
| Ctrl+S | Save the active scene |
| Ctrl+Shift+S | Save the active scene under a new name |
| Ctrl+Z | Undo |
| Ctrl+Y or Ctrl+Shift+Z | Redo |
| Ctrl+C | Copy the selected entities |
| Ctrl+V | Paste |
| Delete or Backspace | Delete the selected entities |
| `` ` `` (backquote) | Show or hide the Console |

## With the pointer over the viewport

| Shortcut | Action |
|---|---|
| Q | Select tool |
| W | Move tool |
| E | Rotate tool |
| R | Scale tool |
| F | Move the camera's focus point to the first selected entity, or to the origin |
| Home | Reset the camera |

These keys do nothing when the pointer is over another panel.

## Mouse

| Input | Where | Action |
|---|---|---|
| Left click | Viewport | Select an entity, or clear the selection |
| Left drag on a gizmo handle | Viewport | Move, rotate or scale |
| Alt + left drag | Viewport | Orbit the camera |
| Alt + middle drag | Viewport | Pan the camera |
| Alt + right drag | Viewport | Zoom the camera |
| Scroll wheel | Viewport | Zoom the camera |
| Right click | Viewport, Hierarchy | Context menu |
| Ctrl + click | Hierarchy | Add to or remove from the selection |
| Shift + click | Hierarchy | Select a range |
| Double click | Assets | Open a scene file |
| Drag | Assets to viewport | Open a scene, or add a model as an entity |

## In dialogs and text fields

| Where | Key | Action |
|---|---|---|
| Open Project | Up, Down, Home, End | Move through the list |
| Open Project | Enter | Open the selected project |
| Open Project | Escape | Cancel |
| Create New Project | Tab | Switch between the name and the location |
| Create New Project | Enter | Create the project |
| Create New Project | Escape | Cancel |
| Asset search box | Enter | Leave the box and keep the search |
| Asset search box | Escape | Leave the box and clear the search |

## Shortcuts shown in menus that do not work

The menus show a shortcut next to some items. These ones are wrong:

| Menu item | Shortcut shown | What the keys do |
|---|---|---|
| File > New Project... | Ctrl+Shift+N | New scene |
| File > Open Project... | Ctrl+Shift+O | Open a scene file |
| File > Save Project | Ctrl+Shift+P | Nothing |
| Edit > Duplicate | Ctrl+D | Nothing |
| Edit > Select All | Ctrl+A | Nothing |

Use the menu items instead.

## Keys that have no action

| Key | Not available |
|---|---|
| N, T | There is no key for creating an entity or loading a test scene |
| Space, P | Play, Pause and Stop are toolbar buttons only |
| Tab, Shift+Tab, Enter, Escape | The Inspector has no editable fields to move between |
| Escape | A gizmo drag cannot be cancelled. Release the button and undo |

## Known limitations

- **Shortcuts are not turned off while you type.** In the asset search box, Backspace removes a character and also deletes the selected entities, and `` ` `` also toggles the Console. Clear the selection before you type there, or use Ctrl+Z afterwards.
- Ctrl+N asks about unsaved changes in the active scene first, although the new scene opens in its own tab and the active scene stays open.
