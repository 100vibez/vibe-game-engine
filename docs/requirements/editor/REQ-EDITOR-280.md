# REQ-EDITOR-280: The Inspector places a 3D collider and the Viewport shows its shape

| Field | Value |
|---|---|
| ID | REQ-EDITOR-280 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #673, part of #558, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/673#issuecomment-7916853112) |
| Crates | `vibe-editor`, `vibe-engine`, `vibe-physics` |

## Requirement

An author SHALL be able to place and turn the 3D collider of an entity in the Inspector and see the resulting collision shape against the scene in the Viewport.

## Rationale

The Inspector changes sizes and surface properties (REQ-EDITOR-072). A marker identifies an entity but does not show where the player meets its shape. An author aligning a box to a gate needs to see both the gate and the box without moving the gate.

## Acceptance criteria

1. The Collider section offers separately named, keyboard-accessible X, Y and Z values for local position in metres and rotation in degrees, using the Transform section's XYZ convention. Missing values show zero. Signed values, typing, dragging and reset work for every 3D shape, including ones whose points are read-only. Changing shape retains the offset. Editing an offset leaves the entity transform, mesh, sizes, model selection, other fields and unknown data intact. Editing another property does not write an omitted offset.
2. One committed entry, reset or complete drag makes one undo step. Cancel restores the starting values. Undo, Redo, save and reopen restore the corresponding pose. For a common Collider section, mixed axes and changing one axis follow REQ-EDITOR-124. A malformed offset is shown as invalid and preserved until explicitly corrected or reset.
3. In the 3D editing view, each selected, visible, enabled entity with a valid collider has a wire outline with a visible stroke (at least 3:1 contrast against each of the light and dark test surfaces) at the pose of REQ-PHYS-034, even for a sensor or an entity with a visible mesh. A box shows its edges, curved shapes show their profile and extent, a hull shows the hull edges and a triangle mesh shows triangle edges. For a model use the selected meshes at their node placements. The outline shows through the entity's own mesh, is clipped to the view and updates by the next drawn frame after an edit, drag, Undo, Redo or selection change when geometry is ready.
4. A hidden or disabled ancestor suppresses the wire as for its descendants' meshes. Deselecting or removing the collider removes the wire. Pending, invalid or failed geometry shows no stale or substitute shape and the Inspector distinguishes waiting from failure. A missing visual model does not hide a valid primitive. The wire takes no pointer input, moves no gizmo and leaves marker visibility and picking unchanged. It is a separate overlay. It contributes nothing to the selection silhouette, gap closing or line width of REQ-EDITOR-240.
5. The wire belongs to the editor's scene view and never appears on the game's picture. For these fields REQ-EDITOR-261 governs editability, as for the other physics fields in REQ-EDITOR-072 criterion 7. While playing in the Viewport the fields remain editable. Changes, Undo and Redo reach the game and change contacts per REQ-PHYS-034. With Play in a Window or without a game the scene stays locked. After Stop the outline reflects the retained scene under REQ-EDITOR-262.

## Verification

Tests named `req_editor_280_*`:

- `crates/vibe-editor/tests/inspector_physics/offsets.rs` types a signed displacement and turn, checks preserved fields, spawning, Undo and Redo.
- `crates/vibe-editor/src/session/collider_preview.rs` checks an unmeshed box wire after scaling and rotation, hidden selection and deselection. `crates/vibe-editor/src/session/collider_preview_model_tests.rs` checks waiting for a model, its node placement and loss of the file.
- The Hierarchy snapshot test covers the visible sensor wire and the two Inspector rows. `crates/vibe-editor/tests/play_game/live_edits.rs` checks the pose edits, Undo and Redo messages reaching the game. The existing Play tests check the lock and kept edits.

Remaining verification includes the full mixed-axis, reset, drag and cancel matrix, projected-edge/contrast tests at both display scales and live contact controls with game input and Stop.

## Notes

At `7e714a48`, `crates/vibe-editor/src/shell/inspector/physics.rs` offers no offset. The marker rules in `shell/viewport/markers/rule.rs` concern icons. This proposal adds no marker group, collider handles, 2D controls or physics simulation in the editor.

ADR-0165 reconciles REQ-EDITOR-072 with REQ-EDITOR-250, 261 and 262. The wire is drawn after the selection pass measured by REQ-EDITOR-240 criterion 2. The implementation uses the same cooked model geometry as the game, with a bounded background queue and the existing edit channel.
