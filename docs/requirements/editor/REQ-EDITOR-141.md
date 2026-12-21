# REQ-EDITOR-141: Moving, rotating and scaling with the gizmo snaps to steps that can be chosen

| Field | Value |
|---|---|
| ID | REQ-EDITOR-141 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #668; `docs/editor/design.md`, "Viewport" |
| Crates | `vibe-editor` |

## Requirement

While snapping is on, a drag of a handle of the gizmo SHALL move by whole steps of the step of moving, turn by whole steps of the step of rotating and scale by whole steps of the step of scaling; the steps SHALL be chosen in the viewport, and holding Ctrl (Cmd on macOS) during a drag SHALL do the opposite of the switch for that drag.

## Rationale

Without snapping, walls, floors and props cannot be put edge to edge or turned by a right angle with the pointer; the values have to be typed in the Inspector one by one. Every shipped editor snaps its transform tools to a grid of steps.

## Acceptance criteria

1. Snapping is off when the editor starts. The snapping button of the viewport turns it on and off and shows the step of the active tool beside its icon ("0.25 m", "15°", "0.1"); it is drawn filled while on.
2. The menu beside it chooses the step of moving (0.01 to 10 m), of rotating (1° to 90°) and of scaling (0.01 to 1) from lists of steps.
3. Move along an axis of the world: the coordinate of the entity along that axis is a whole multiple of the step at every point of the drag; the other coordinates do not change. A surface drag ignores both snapping and its modifier (REQ-EDITOR-279).
4. Move along an axis of the entity (REQ-EDITOR-063): the distance moved along that axis is a whole multiple of the step.
5. Rotate: the angle turned is a whole multiple of the step.
6. Scale: the change of the scale along the axis is a whole multiple of the step, and the scale stays at least one step.
7. With several entities selected, the others get the same snapped change (REQ-EDITOR-062); a drag stays one undo step (REQ-EDITOR-027).
8. While snapping is off, a drag with Ctrl (Cmd) held snaps; while it is on, a drag with Ctrl (Cmd) held does not.

## Verification

Unit tests `req_editor_141_*` in `crates/vibe-editor/src/gizmo/snap.rs` check the arithmetic of criteria 3 to 6. Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/snapping.rs`, named `req_editor_141_*`, drag the handles of a cube with snapping on and off and check its transform.

## Notes

The steps are not saved yet: every start of the editor begins with snapping off and the default steps (0.25 m, 15°, 0.1).
