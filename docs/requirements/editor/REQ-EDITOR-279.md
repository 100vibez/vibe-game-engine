# REQ-EDITOR-279: A model dropped or moved in the viewport lands on the surface under the pointer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-279 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #674, found while the demo's levels were made in the editor (#660, #558), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/674#issuecomment-7897069737) |
| Crates | `vibe-editor` |

## Requirement

A model dropped from the Assets pane on the viewport SHALL be placed with its origin on the first drawn surface under the pointer, and on the ground as before when there is none. With the Move tool, a drag of a handle that starts with Shift held SHALL move the selection the same way. A choice in the viewport SHALL turn the placed entity so that its up or its front follows the normal of that surface.

## Rationale

Before #674 a drop always used the ground in 3D and the Move handles constrained movement to axes. Placing the demo's lamps and power box on walls required typing positions and rotations. The editor already tests visible mesh triangles for a click (REQ-EDITOR-024). Placement also needs the face normal and, in Play, the places of the game at the time it answers.

The origin of the model goes on the surface, not the lowest point of its bounds. It is the point the Transform shows and the one REQ-EDITOR-030 already places, and it does not depend on reading the model first. A model whose origin is not at its base therefore sinks into the surface or stands off it, as it does on the ground today.

Front is +Z, the side a glTF model faces by the glTF convention. It is not `Transform::forward` (−Z), which is where cameras and lights look.

## Acceptance criteria

1. A model dropped where the pointer is over a surface adds its entity (REQ-EDITOR-030) with its origin at the nearest point where the ray under the pointer meets a surface, at any distance in front of the camera. The point is correct within the larger of 1 mm and 10⁻⁵ of the largest absolute coordinate of the point or of the camera.
2. Surfaces are the triangles of the meshes the Viewport draws, at their entities' world transforms (REQ-EDITOR-069). The back of a triangle counts only where it is drawn, as for a click (REQ-EDITOR-024).
   - Entities locked against selection (REQ-EDITOR-114) are surfaces.
   - Sprites, markers, the grid, the gizmo and entities that are not drawn are not.
   - During a Shift drag, the moved entities and their descendants are not surfaces.
   - Of surfaces at the same distance, the one of the later entity is hit, as for a click.
3. When no surface is under the pointer, the rule of REQ-EDITOR-030 places the entity. It goes where the ray meets the plane Y = 0 when that point is in front of the camera and less than 100 units away. Otherwise it goes 5 units in front of the camera along the ray.
4. A button in the group of the gizmo's choices (REQ-EDITOR-140, criterion 2) chooses the alignment: Off, Up or Front.
   - Off is the choice when the editor starts, and it is not saved in the scene.
   - The button has a tooltip and an accessible name that say the current choice.
   - With Off, the rotation is not changed: a dropped model has no rotation, and a moved entity keeps the rotation it had when the drag began.
   - With Up, the entity's world rotation is its starting rotation turned by the shortest turn that brings its up (+Y) to the normal. With Front, the turn brings its front (+Z) to the normal instead.
   - The starting rotation is none for a drop and the rotation at the start of the drag for a move. It is never the previous point of the drag.
   - The normal is that of the triangle hit, on the side of the camera. On the plane Y = 0 the normal is +Y.
   - A placement 5 units in front of the camera keeps the starting rotation.
   - For an entity with no parent, or whose ancestors have the same scale on every axis, the angle between its world up (or front) and the normal is less than 0.1°.
5. With the Move tool, a drag that starts on a handle with Shift held places the selection on the surface under the pointer, as in criteria 1 to 4, at each point of the drag, instead of moving it along the axis.
   - The origin of the gizmo's entity goes to the surface point, not the point of the handle that was grabbed.
   - The handles of either space (REQ-EDITOR-063) start it.
   - Shift is read when the drag starts: pressing or releasing it during the drag changes nothing.
   - Snapping (REQ-EDITOR-141) and Ctrl (Cmd on macOS) do not apply to it.
   - With Rotate or Scale, Shift changes nothing.
   - Without Shift, a drag is unchanged.
6. In a Shift drag the gizmo's entity is placed and turned as in criteria 1 to 4. The other selected entities that have no selected ancestor (REQ-EDITOR-062, criterion 5) move in the world by the same displacement vector as its origin, and are not turned. Descendants, selected or not, keep their own transforms and so follow their parent, its turn included.
7. A placed entity's own transform is computed from its world position and world rotation through its parent's world matrix, as for a gizmo drag (REQ-EDITOR-069).
   - Its scale does not change.
   - A parent scaled differently on its axes gives a turned child a shear (REQ-EDITOR-069, Notes). The local rotation is then the inverse of the rotation of the parent's world matrix times the wanted world rotation, as `with_same_change` does, and the 0.1° of criterion 4 does not apply.
   - A Shift drag does not start, and changes nothing, when an entity it would move has a parent whose world matrix cannot be inverted: a scale of 0 or a value that is not finite.
8. A drop, with its turn, is one undo step (REQ-EDITOR-030, criterion 3).
   - A Shift drag is one undo step for all the moved entities (REQ-EDITOR-027 and REQ-EDITOR-062, criterion 6), and undo restores their positions and rotations.
   - Escape during a Shift drag restores every transform it changed and records no undo step (REQ-EDITOR-062, criterion 7).
   - A Shift drag that ends with the transforms it began with records nothing (REQ-EDITOR-027, criterion 4).
9. While a game plays in the Viewport (REQ-EDITOR-264), a drop is answered in three stages.
   - At the release: the ray is that of the camera view sent with the frame shown at that moment (REQ-CORE-027, criterion 1).
     - When the game has the input, or the frame shown has no camera view, nothing is added and the Console says why.
     - Otherwise the editor asks the game for its places, which the game answers at once from the frame it drew last (REQ-CORE-027, criterion 4). That frame can be newer than the one shown, and the ray is kept: a surface that moved between the two frames is met where the newer frame drew it.
   - Pending: until the answer comes, nothing is added and the scene does not change.
     - Giving the input to the game after the release does not cancel the drop.
     - A new drop replaces the pending one, which adds nothing.
     - A change of the active scene, Stop, or 2 seconds without an answer ends the drop without adding anything, and the Console says so.
   - Answered: the model is added once, as one undo step, on the surfaces of the answer under that ray, as a click finds them (REQ-EDITOR-273).
     - When none is under it, the ray places it by criterion 3.
   - A Shift drag during Play is a drag along the axis, as without Shift.
   - While the scene cannot be changed, nothing is added (REQ-EDITOR-030, criterion 5) and no drag starts (REQ-EDITOR-025, criterion 4).
10. In the 2D mode (REQ-EDITOR-148), a model still lands on the plane Z = 0. Shift and the alignment change nothing there.

## Verification

The following tests in `crates/vibe-editor` have the prefix `req_editor_279_` and need no window.

- Criteria 1–4 and 10. `src/session/surface/tests.rs` checks the ground limit, distant and hidden meshes, tied faces and their transformed normals. `src/shapes.rs` checks a back face. `tests/viewport_tools/surface.rs` drops a tile on a locked wall, checks the turn and cycles the accessible choices and tooltips at 1280 × 720. It also checks Off and 2D.
- Criteria 5–8. The same viewport tests drag handles in either space, change modifiers, check group movement, Rotate, Scale, Escape, undo and redo. The session tests cover an unselected child, a return to the start, a turned parent with uniform, uneven or zero scale, and a turn followed by a miss.
- Criterion 9. `tests/play_game/game_tools/surface.rs` drops over a test game's displaced cube using delayed answers. It checks input ownership, missing camera, replacement, fallback, undo, expiry, Stop, Restart Scene, changing the active scene and Shift Move.

## Notes

ADR-0149 records the choice of triangle and the handling of delayed replies. The model's origin can put part of it below the surface. Dropping on the Hierarchy (REQ-EDITOR-116) still places it at the origin.

Left out: lifting the model by its bounds, a free move without Shift, turning other selected roots, placing on sprites, and Shift drags during Play.
