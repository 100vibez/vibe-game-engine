# REQ-EDITOR-063: The handles of the gizmo can follow the rotation of the entity

| Field | Value |
|---|---|
| ID | REQ-EDITOR-063 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #183; issue #125 |
| Crates | `vibe-editor` |

## Requirement

The toolbar of the Viewport pane SHALL let the user choose between the axes of the world and the axes of the entity. With the axes of the entity, the handles of the gizmo SHALL point along the axes of the entity the gizmo is on, turned by its rotation, and a drag SHALL move along that axis, turn around it, or scale its value.

## Rationale

With handles along the world axes only, a rotated entity cannot be moved along its own forward direction, and its Scale handle does not point in the direction in which the entity grows (issue #125).

## Acceptance criteria

1. The controls of the viewport have one button for the axes after the tools (REQ-EDITOR-140), named Local axes. The world's axes are chosen when the editor starts; a click switches between the two; its icon is the globe for the axes of the world and the transparent cube for those of the entity, and it reports itself as selected to assistive technology while the axes of the entity are chosen.
2. While Local is off, the handles point along the world axes (REQ-EDITOR-025, 026).
3. While Local is on, Move: dragging the X arrow of a rotated entity moves it along its own X axis; its rotation and scale do not change. Shift Move on a surface works in either space without constraining the movement to the axis (REQ-EDITOR-279).
4. While Local is on, Rotate: dragging along the Y ring turns the entity around its own Y axis; its position and scale do not change.
5. While Local is on, Scale: the X handle points along the entity's own X axis, and dragging it changes the X scale only.
6. With several entities selected, the others get the same change as the entity the gizmo is on (REQ-EDITOR-062).

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/local_axes.rs`, named `req_editor_063_*`. The snapshots of the interface show the button.

## Notes

The choice is `EditorSession::gizmo_space`, a `GizmoSpace`. It is not saved: every start of the editor begins with the world axes. The axes of a drag are those of the entity when the drag began. For the hit test and the drag, the ray of the pointer is turned into the frame of the handles, so the old gizmo's math for world axes is reused unchanged. The axes are the entity's world axes: its own rotation turned by the rotations of its ancestors (REQ-EDITOR-069). With several entities, each one does not move along its own axis: all get the change of the entity with the gizmo.
