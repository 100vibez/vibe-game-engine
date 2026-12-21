# REQ-EDITOR-279: A model dropped or moved in the viewport lands on the surface under the pointer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-279 |
| Area | Editor |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #674, found while the demo's levels were made in the editor (#660, #558), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/674#issuecomment-7897069737) |
| Crates | `vibe-editor` |

## Requirement

A model dropped from the Assets pane on the viewport SHALL be placed with its origin on the first drawn surface under the pointer, and on the ground as before when there is none. With the Move tool, a drag of a handle that starts with Shift held SHALL move the selection the same way. A choice in the viewport SHALL turn the placed entity so that its up or its front follows the normal of that surface.

## Rationale

A drop puts the entity where the ray under the pointer meets the plane Y = 0 (`pick::ground_point`, called by `drop_asset` in `crates/vibe-editor/src/shell/viewport/mod.rs`), and the gizmo moves only along an axis. The wall lamps of the courtyard and the room, and the power box of the demo, hang on walls. Each was dropped on the ground, then moved and turned by typing its position and rotation, after working out where the face of the wall is from the wall's transform and scale (#674).

The editor already finds the drawn mesh under the pointer for a click (REQ-EDITOR-024). `Shape::hit` in `crates/vibe-editor/src/shapes.rs` tests the triangles as drawn, but it returns only the distance and not the triangle or its normal.

The origin of the model goes on the surface, not the lowest point of its bounds. It is the point the Transform shows and the one REQ-EDITOR-030 already places, and it does not depend on reading the model first. A model whose origin is not at its base therefore sinks into the surface or stands off it, as it does on the ground today.

Front is +Z, the side a glTF model faces by the glTF convention. It is not `Transform::forward` (−Z), which is where cameras and lights look.

While a game plays in the Viewport, the pane shows the game's picture and returns before `drop_asset` (`mod.rs`, lines 63–66). A model dropped on that picture is therefore not added today. The session operation of REQ-EDITOR-030, criterion 5, is what its test drives.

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

The following `req_editor_279_*` tests are planned.

- `crates/vibe-editor/tests/viewport_tools/drop.rs`, with egui_kittest: drag a tile onto a cube, a turned cube, the face of a wall and two overlapping surfaces, then onto empty sky. Place the ground at 99.9 and at exactly 100 units, the second along the ray. Drop on a locked entity and on a mesh whose back faces the camera. Check each case with alignment Off, Up and Front, and once at coordinates near 30,000. Repeat in the 2D mode. This covers criteria 1 to 4 and 10.
- `crates/vibe-editor/tests/viewport_tools/main.rs` covers criteria 5 to 8. It does Shift drags of the Move handle across two cubes, the pointer passing over the moved entity and its child. These run with a selected parent and a selected child, an unselected child and a second selected root. They also run with a child of a turned parent, with a child of a parent scaled (1, 2, 1), where the stored local rotation is compared with the rotation taken from the parent's world matrix, and with a parent scaled 0, and with snapping on and Ctrl held. Shift is pressed and released during a drag, and a drag runs with Rotate. The tests then check Escape, a drag back to the start, undo and redo.
- `crates/vibe-editor/tests/session/viewport.rs`: the operations of the session, with exact points, normals and rotations, from the rotation at the start.
- `crates/vibe-editor/tests/play_game/`, with a lightweight test program that moves an entity away from its place in the scene: criterion 9. The program can hold back its answer to `ToGame::AskPlaces`. Cover a drop with the editor input and with the game input. Cover a frame shown without a camera view, and a held answer that then comes, so that the model is added once and one undo removes it. Cover a second drop while the first is pending, so that only the second is added and one undo removes it, and the input given to the game while pending. Cover an answer held past 2 seconds, Stop, and a change of the active scene while pending. Cover a drop on a locked entity, and a Shift drag.
- An inspection of the button in the group, with its tooltip and accessible name, at 1280 × 720 points.

## Notes

The pivot lands on the surface. Keep the direction by default, with Up and Front optional. Confirm delayed replies during Play at G3.

Before implementation, amend the following:

- [REQ-EDITOR-030](REQ-EDITOR-030.md): its statement ("at the point of the ground under the pointer"), criterion 2 and the note on misses become the fallback of this requirement. The note's "more than 100 units away" becomes "100 units or more away", as `ground_point` compares. Criterion 5 gains the shell path of criterion 9. That requirement is Verified, so its tests `req_editor_030_*` are run again with the change.
- [REQ-EDITOR-140](REQ-EDITOR-140.md), criterion 2: the new button.
- The Shift drag is an exception to the following, each of which gains a line naming it:
  - [REQ-EDITOR-026](REQ-EDITOR-026.md), criterion 1: along the axis, other coordinates kept.
  - [REQ-EDITOR-062](REQ-EDITOR-062.md), criterion 1: the same distance along the axis, rotation kept.
  - [REQ-EDITOR-063](REQ-EDITOR-063.md): the axes of the entity.
  - [REQ-EDITOR-141](REQ-EDITOR-141.md): snapping and Ctrl.
  - [REQ-EDITOR-069](REQ-EDITOR-069.md), criterion 4: a world change through the parent.
  - [REQ-EDITOR-273](REQ-EDITOR-273.md): drags and picking during Play.
- Update the manual (`docs/editor/asset-browser.md`, "Dropping assets into the viewport", and `docs/editor/entity-operations.md`) with the implementation.

The hit test is shared with a click (REQ-EDITOR-024) but differs from it: locked entities count, and markers, sprites and the moved entities do not. A drop on the Hierarchy (REQ-EDITOR-116) still places the entity at the origin.

Left out: lifting the model by its bounds so that it touches the surface, a free move without Shift, turning the other selected entities, placing on sprites, and Shift drags during Play. G3 decides how the normal is taken from `Shape::hit`, and how a drop during Play asks the game for its places and waits for them. Answering from the frame shown rather than the one drawn last would need a change to REQ-CORE-027, which this requirement does not ask for.
