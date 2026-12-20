# REQ-EDITOR-280: The Inspector places a 3D collider and the Viewport shows its shape

| Field | Value |
|---|---|
| ID | REQ-EDITOR-280 |
| Area | Editor |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #673, part of #558 |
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
5. The wire belongs to the editor's scene view and never appears on the game's picture. For these fields REQ-EDITOR-261 governs editability in place of the blanket Play lock in REQ-EDITOR-072 criterion 7. While playing in the Viewport the fields remain editable. Changes, Undo and Redo reach the game and change contacts per REQ-PHYS-034. With Play in a Window or without a game the scene stays locked. After Stop the outline reflects the retained scene under REQ-EDITOR-262.

## Verification

Planned `req_editor_280_*` tests:

- **1–2.** In `crates/vibe-editor/tests/inspector_physics.rs` drive the fields by accessible names. Type a negative displacement and a 90° turn, drag over several frames, cancel, reset, undo and redo. Compare the saved data of two differently placed entities, including omitted and unknown fields. Reopen, spawn and compare the axes and origins as in REQ-SCENE-050. Exercise malformed values and shape changes.
- **3–4.** In `crates/vibe-editor/tests/viewport_tools` use the box of REQ-PHYS-034 under a parent. Project independently calculated corners and compare drawn edge midpoints within two physical pixels in perspective and orthographic views at one and two pixels per point. Check each shape family, an asymmetric generated model, a held then completed load, missing file, visibility transitions, clipping, selection through a wire and gizmo drags. Measure the stroke against white and black unlit boxes away from corners and inspect repeated pictures. Move just the wire across a selected mesh and check that its silhouette outline stays put and retains its width away from the wire. Confirm alignment by rays on both sides of the drawn boundary in the spawned scene.
- **5.** Extend the connected Game tests in `crates/vibe-editor/tests/play_game` to check the edit, Undo and Redo messages, the game picture without wire and the locked window and no-game modes. In a running fixture move the collider of a gate across a dynamic box's path. Verify a hit, a miss after Undo and a hit after Redo with the box returned to its starting conditions each time. Check the outline on Stop with Keep Edits on and off.

## Notes

At `7e714a48`, `crates/vibe-editor/src/shell/inspector/physics.rs` offers no offset. The marker rules in `shell/viewport/markers/rule.rs` concern icons. This proposal adds no marker group, collider handles, 2D controls or physics simulation in the editor.

Acceptance requires amending REQ-EDITOR-072 criterion 7 and its Notes to match REQ-EDITOR-250, 261 and 262, revisiting its Verified status and clarifying that REQ-EDITOR-240 criterion 2 measures the selection pass before editor overlays. The proposal depends on REQ-PHYS-034 and REQ-SCENE-050. G3 must account for sharing geometry with the game, large model costs and live edits under ADR-0030 and ADR-0115. It does not choose a rendering or channel API.
