# REQ-EDITOR-143: The axis gizmo shows how the view is turned, and a click on it looks along an axis or switches the projection

| Field | Value |
|---|---|
| ID | REQ-EDITOR-143 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #668; `docs/editor/design.md`, "Viewport" |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL show the axes of the world as the camera sees them in a circle at its top right, and a click on the end of an axis SHALL turn the camera to look along that axis at the same focus point, a click on its centre SHALL switch between perspective and orthographic projection, and a drag on it SHALL orbit the camera.

## Rationale

Without the axes the user cannot tell which way is X in a scene of grey boxes, and getting a view straight down or straight from the side takes careful dragging. The axis gizmo of shipped editors answers both with one glance and one click.

## Acceptance criteria

1. The gizmo is a circle of 40 points radius under the right group of controls. Each positive axis is a disc of its axis colour with its letter in `text.on-kind`, on a line from the centre; each negative axis is a ring of its colour. The ends are drawn far to near, so the nearer covers the farther.
2. The ends follow the camera: with the camera of a new scene, +X points to the lower right and +Y up.
3. A click on the end of an axis puts the camera on that side of its focus point, looking at it along the axis: a click on +Y gives the view from above, on +X the view from the right, on +Z the view from the front. The focus point and the distance do not change.
4. A click on the centre switches between perspective and orthographic projection (REQ-EDITOR-144).
5. A drag on the gizmo orbits the camera as Alt and the left button do (REQ-EDITOR-004).
6. The end under the pointer is lighter, and has a tooltip with the name of the view.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/axis_gizmo.rs`, named `req_editor_143_*`, click each end and the centre and read the camera of the session.
