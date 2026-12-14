# REQ-EDITOR-116: The header of the Hierarchy adds entities

| Field | Value |
|---|---|
| ID | REQ-EDITOR-116 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #665; `docs/editor/design.md`, "Hierarchy" |
| Crates | `vibe-editor` |

## Requirement

The header of the Hierarchy SHALL have an Add button that opens the Create menu, and a model dropped on the pane from Assets SHALL become an entity of the scene.

## Rationale

Adding an entity needed the Entity menu or a right click (design page, "Hierarchy"); the empty state says what to do next and must be true.

## Acceptance criteria

1. The Add button shows the `plus` icon, has the accessible name "Add entity" and opens a menu with the items of Create of the context menu (REQ-EDITOR-010, criterion 3).
2. A model dropped from Assets on the rows, under them, or on the empty state of an empty scene becomes a root entity at the origin of the scene, as one step of undo.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/header.rs` and `req_editor_116_a_model_dropped_on_the_hierarchy_is_added` in `crates/vibe-editor/tests/viewport_tools/drop.rs`, named `req_editor_116_*`.
