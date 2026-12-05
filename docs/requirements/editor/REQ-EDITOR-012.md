# REQ-EDITOR-012: The name and the Enabled flag are changed in the Inspector

| Field | Value |
|---|---|
| ID | REQ-EDITOR-012 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #69; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Inspector pane SHALL let the user change the name and the Enabled flag of the selected entity, each change as one step that can be undone.

## Rationale

In the old interface the name in the Inspector cannot be edited, and the Enabled checkbox changes the scene directly, outside the undo history (issue #47).

## Acceptance criteria

1. Enter in the Name field, or moving the focus elsewhere, gives the entity the typed name; one undo brings back the old name.
2. Escape in the Name field leaves the name unchanged and adds no undo step.
3. Spaces around the typed name are dropped. An empty name is refused and the old name stays, as in the Hierarchy (REQ-EDITOR-008).
4. A name being typed is given to the entity it was typed for, also when the click that moves the focus away selects another entity.
5. A click on the Enabled checkbox turns the flag over; one undo brings it back.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/inspector.rs` and a test of the operation in `crates/vibe-editor/tests/session/inspector.rs`, all named `req_editor_012_*`.
