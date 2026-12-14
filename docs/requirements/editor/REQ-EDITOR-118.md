# REQ-EDITOR-118: The Hierarchy is used with the keyboard

| Field | Value |
|---|---|
| ID | REQ-EDITOR-118 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #665; `docs/editor/design.md`, "Hierarchy" |
| Crates | `vibe-editor` |

## Requirement

While the Hierarchy has the focus, keys SHALL rename the selected entity, move the selection between rows, and show and hide children.

## Rationale

Every command must be reached from the keyboard (design page, "The keyboard reaches everything"; F2 renames in place).

## Acceptance criteria

1. F2 starts renaming the selected entity when one entity is selected (REQ-EDITOR-008).
2. Down and Up select the next and the previous row alone and scroll to it; with nothing selected they select the first row.
3. Right shows the children of a selected row with hidden children, or else selects its first child; Left hides the children of a selected row whose children are shown, or else selects its parent.
4. The keys do nothing while a text field has the focus or while the pane does not have it.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/keys.rs`, named `req_editor_118_*`.
