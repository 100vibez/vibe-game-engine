# REQ-EDITOR-013: The transform is changed in the Inspector, one undo step per change

| Field | Value |
|---|---|
| ID | REQ-EDITOR-013 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #69; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Inspector pane SHALL let the user change the position, rotation and scale of the selected entity by dragging a field or typing a number, and each drag or typed number SHALL be one step that can be undone.

## Rationale

In the old interface the transform fields cannot be edited, and the transform command of the gizmo merges every transform change of an entity into the previous one, so that several drags become one undo step (issue #47).

## Acceptance criteria

1. Dragging a field sideways changes its value while the drag goes on; the scene shows each new value.
2. One drag, however many frames it lasts, is one undo step: one undo brings back the value from before the drag. Two drags one after the other are two undo steps.
3. A click on a field lets the user type a number; Enter or moving the focus elsewhere applies it as one undo step. Escape leaves the value unchanged.
4. A rotation typed or dragged in degrees is stored as the rotation those Euler angles describe, and the fields keep showing the angles as entered while the rotation is not changed elsewhere (for example 120 degrees about Y stays 120 and is not shown as an equivalent triple of other angles).

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/inspector/` and a test of the operation in `crates/vibe-editor/tests/session/inspector.rs`, all named `req_editor_013_*`. `crates/vibe-editor/tests/inspector/transform.rs` checks that the value and the scene change while the drag goes on (criterion 1, `req_editor_013_the_value_and_the_scene_change_while_the_drag_goes_on`), that moving the focus elsewhere applies a typed number (criterion 3, `req_editor_013_a_typed_number_is_applied_when_the_focus_moves_elsewhere`) and that a dragged rotation keeps its angles (criterion 4, `req_editor_013_a_dragged_rotation_keeps_the_angles_as_dragged`).

## Notes

The Euler angles shown for a rotation set elsewhere (by undo, by a file, by another pane) are one of the triples that describe it; they may differ from the angles first typed.
