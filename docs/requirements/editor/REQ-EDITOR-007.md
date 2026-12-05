# REQ-EDITOR-007: Entities are selected in the Hierarchy

| Field | Value |
|---|---|
| ID | REQ-EDITOR-007 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #68; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Hierarchy pane SHALL let the user select one entity, several entities and a range of entities, and SHALL show which entities are selected.

## Rationale

Every other operation acts on the selection. The bindings are those documented for the old interface.

## Acceptance criteria

1. A click on a row selects that entity only.
2. Ctrl + click (Cmd on macOS) adds the entity to the selection, or removes it when it is selected.
3. Shift + click selects the visible rows from the row of the last click without Shift to the clicked row, in either direction.
4. A click in the empty space under the rows clears the selection.
5. The row of a selected entity is drawn as selected and reports it to assistive technology.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/main.rs`, named `req_editor_007_*`.
