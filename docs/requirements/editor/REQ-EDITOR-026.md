# REQ-EDITOR-026: Dragging a handle moves, rotates or scales the entity along its axis

| Field | Value |
|---|---|
| ID | REQ-EDITOR-026 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #72; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

A drag with the left button that starts on a handle of the gizmo SHALL change the transform of the entity the gizmo is on along that handle's world axis: its position with Move, its rotation with Rotate, and its scale with Scale.

## Rationale

This is how the transform tools of the old interface work, and the new viewport keeps their behaviour. The motion is computed by the old gizmo's drag math (`GizmoDragState`), which needs no toolkit.

## Acceptance criteria

1. Move: dragging the X arrow moves the entity along X by about the distance the pointer moved in the scene; its Y and Z position, rotation and scale do not change. A 3D Shift Move drag outside Play follows the surface instead (REQ-EDITOR-279).
2. Rotate: dragging along the Y ring turns the entity around the world Y axis; its position and scale do not change.
3. Scale: dragging the box of the X handle away from the entity multiplies its X scale by about the ratio of the distances from the entity; its Y and Z scale and its position do not change.
4. The camera does not move during a drag.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/`, named `req_editor_026_*`. They press on a handle found by projecting a point of the scene, drag to another projected point, and read the transform from the session.

## Notes

As in the old interface, one drag multiplies a scale by no less than 0.1 and no more than 10, and the handles follow the world axes, also for a rotated entity, unless the user chose the axes of the entity (REQ-EDITOR-063). The other selected entities get the same change (REQ-EDITOR-062). Handles for planes, free moves, screen-space rotation and uniform scale, and snapping are not part of this requirement; cancelling a drag with Escape is REQ-EDITOR-049 (issue #47 lists them for the old interface). During a drag the entity changes in the scene directly; the drag is recorded when it ends (REQ-EDITOR-027). The gizmo of a child is at its world position, and the change is stored in the child's own transform, relative to its parent (REQ-EDITOR-069).
