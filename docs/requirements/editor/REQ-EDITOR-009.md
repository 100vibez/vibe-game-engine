# REQ-EDITOR-009: An entity is given another parent by dragging it in the Hierarchy

| Field | Value |
|---|---|
| ID | REQ-EDITOR-009 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #68; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Hierarchy pane SHALL let the user move entities under another entity, or make them roots, by dragging their rows, and each move SHALL be undoable.

## Rationale

The old interface cannot make an entity the child of another or change a parent; parent links exist only in scenes written elsewhere (`docs/editor/entity-operations.md`).

## Acceptance criteria

1. Dropping a row on another row makes the dropped entity a child of that entity; the parent is expanded so that the child is visible.
2. Dropping a row on the empty space under the rows makes the entity a root.
3. Dragging a selected row moves every selected entity; dragging a row that is not selected moves that entity only.
4. An entity cannot be dropped on itself or on one of its descendants: nothing changes and no undo step is added.
5. When an entity and one of its descendants are moved together, only the entity changes parent and the descendant stays under it.
6. One undo takes back the move of one entity.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/main.rs` and a test of the rules in `crates/vibe-editor/tests/session/main.rs`, all named `req_editor_009_*`. That a collapsed parent is expanded by the drop (criterion 1) is checked by `req_editor_009_a_drop_on_a_collapsed_row_expands_it`, and that a row that is not selected moves alone (criterion 3) by `req_editor_009_a_drag_of_a_row_that_is_not_selected_moves_that_entity_only`.

## Notes

A move of several entities is one undo step per entity, like deleting several entities: the command history has no grouping yet. A drop between two rows changes the order of entities under one parent: REQ-EDITOR-115.
