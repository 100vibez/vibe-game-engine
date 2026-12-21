# REQ-EDITOR-053: A right click in the viewport opens a context menu

| Field | Value |
|---|---|
| ID | REQ-EDITOR-053 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #158 |
| Crates | `vibe-editor` |

## Requirement

A right click in the viewport SHALL open a menu with the operations on the entity under the pointer, the creation of an entity, and the camera's Focus and Reset.

## Rationale

The entities are seen in the viewport, but their operations could be reached only through the Hierarchy, the menu bar or a key. The reset of the camera was the Home key alone, which the keyboard of a Mac laptop does not have, and nothing in the interface showed that it exists.

## Acceptance criteria

1. A right click in the viewport opens a menu while a scene is open. On a selectable stack badge, choose the entity first (REQ-EDITOR-286). Only confirmation opens the context menu. With no scene open, no menu opens.
2. A right click on an entity that is not selected selects that entity only. On a selected entity, and on empty space, the selection stays as it is.
3. On an entity the menu has Create, Duplicate, Copy, Paste, Delete, Focus on Selection and Reset Camera. On empty space it has Create, Paste, Focus on Selection and Reset Camera.
4. Create offers Empty Entity, Cube, Plane and Sphere, as in the Hierarchy (REQ-EDITOR-010). Duplicate, Copy, Paste and Delete do what the items of the Edit menu do.
5. Focus on Selection does what the Focus button does (REQ-EDITOR-028) and is disabled with nothing selected. Reset Camera puts the camera where it starts, as the Home key does.
6. Paste is disabled while nothing was copied. In play mode, while the scene cannot be changed (REQ-EDITOR-261), Create, Duplicate, Paste and Delete are disabled; Copy and the two camera items are not.
7. Choosing an item closes the menu.

## Verification

Tests named `req_editor_053_*` in `crates/vibe-editor/tests/viewport_tools/menu.rs`, with `egui_kittest`.

`req_editor_053_create_offers_each_kind_and_copy_copies` and `req_editor_053_create_is_disabled_in_play_mode` check the items of Create, Copy and Create in play mode. `req_editor_053_copy_puts_the_names_on_the_system_clipboard` checks that Copy puts the names on the system clipboard, as Copy of the Edit menu does (REQ-EDITOR-041, criterion 7; #489).

## Notes

The menu has no Rename: an entity is renamed in the Hierarchy or the Inspector. A created entity is placed where Create of the Hierarchy places it, not under the pointer.

Alt and a drag with the right button still zooms (REQ-EDITOR-004); a drag is not a click and opens no menu. A right click without movement while Alt is held opens the menu; that case has no test.
