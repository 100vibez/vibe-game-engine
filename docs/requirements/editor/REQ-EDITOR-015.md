# REQ-EDITOR-015: The Inspector follows the selection and the scene

| Field | Value |
|---|---|
| ID | REQ-EDITOR-015 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #69; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Inspector pane SHALL show the current selection and the current values of the scene after every change, whatever made the change.

## Rationale

The old Inspector is not rebuilt while the same entity stays selected (`app/panel_sync/inspector.rs`), so it shows old values after a gizmo drag or an undo until the entity is selected again (issue #47).

## Acceptance criteria

1. Selecting another entity in the Hierarchy shows that entity in the Inspector in the same frame.
2. An undo or a redo of a change made in the Inspector shows the value from before or after the change in the next frame.
3. A change of the selected entity made elsewhere (another pane, a menu, an operation of the session) is shown in the next frame.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/inspector.rs`, named `req_editor_015_*`.
