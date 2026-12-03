# REQ-EDITOR-041: Keyboard shortcuts carry out the actions of the menus

| Field | Value |
|---|---|
| ID | REQ-EDITOR-041 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #47; issue #73; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL carry out an action when its keyboard shortcut is pressed, by the rule that enables its menu item, and SHALL NOT take a key that a dialog or a text field needs.

## Rationale

In the old interface a shortcut and its menu item are separate code, and Delete or Backspace pressed while a name is typed can delete the selected entity. Here a shortcut and its item are one action.

## Acceptance criteria

1. Ctrl+N is New Scene, Ctrl+O Open Scene, Ctrl+S Save Scene, Ctrl+Shift+S Save Scene As and Ctrl+W Close Scene.
2. Ctrl+Z is Undo; Ctrl+Y and Ctrl+Shift+Z are Redo. Ctrl+C is Copy, Ctrl+V Paste, Ctrl+D Duplicate and Ctrl+A Select All. Delete and Backspace are Delete.
3. The backquote key hides the Console when it is shown and shows it when it is hidden (REQ-EDITOR-042).
4. A shortcut whose menu item is disabled does nothing.
5. No shortcut works while a dialog is open.
6. While a text field has the keyboard, only the shortcuts of criterion 1 work; the other keys go to the text field.
7. Copy and Paste are also carried out when they arrive as the clipboard events that the window makes of Ctrl+C and Ctrl+V. Copy puts the names of the copied entities on the system clipboard.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/menus.rs`, named `req_editor_041_*`; Ctrl+W is in `req_editor_039_closing_a_scene_with_changes_asks_about_that_scene_only`.

## Notes

On macOS Cmd takes the place of Ctrl. The window passes on a Paste only when the system clipboard holds text or a picture, which is why Copy puts the names there; the entities themselves are kept by the editor. This path through the real window is not covered by an automatic test.
