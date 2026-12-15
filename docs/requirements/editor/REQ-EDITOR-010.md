# REQ-EDITOR-010: The Hierarchy has a context menu for the entity under the pointer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-010 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #68; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

A right click in the Hierarchy pane SHALL open a menu whose items act on the entity under the pointer, or on the whole selection when that entity is part of it.

## Rationale

In the old interface the context menu acts on the current selection and ignores what is under the pointer, and its Duplicate item is not implemented (issue #47).

## Acceptance criteria

1. A right click on a row that is not selected selects that entity only; a right click on a selected row keeps the selection.
2. The menu of a row has Create, Rename, Duplicate, Copy, Paste and Delete. The menu of the empty space under the rows has Create and Paste only.
3. Create offers Empty Entity, Cube, Plane and Sphere and adds a root entity: "New Entity" for Empty Entity, and otherwise one with the name of the shape. The components of the shapes are stated by REQ-SCENE-013.
4. Copy puts the selected entities on the editor's clipboard; Paste adds copies of them and selects the copies; Paste is disabled while the clipboard is empty.
5. Duplicate adds copies of the selected entities and selects them; one undo removes them.
6. Delete removes the selected entities and clears the selection.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/context_menu.rs` and `req_editor_010_duplicate_selects_the_copies` in `crates/vibe-editor/tests/session/main.rs`, all named `req_editor_010_*`. Create > Cube and Create > Sphere (criterion 3) are checked by `req_editor_010_create_cube_and_create_sphere_add_a_root_named_after_the_shape`.

## Notes

Duplicate copies and then pastes, so it replaces the content of the clipboard, as in the old interface. What a copy takes with it and where Paste and Duplicate put the copies is REQ-EDITOR-265.

Copy also puts the names of the entities on the system clipboard, as Copy of the Edit menu does (REQ-EDITOR-041, criterion 7): the window passes on a Paste only when the system clipboard holds something. `req_editor_010_copy_also_puts_the_names_on_the_system_clipboard` checks it (#489).
