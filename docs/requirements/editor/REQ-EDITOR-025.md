# REQ-EDITOR-025: The viewport shows the gizmo of the chosen transform tool on the selection

| Field | Value |
|---|---|
| ID | REQ-EDITOR-025 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #72; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Viewport pane SHALL let the user choose the tool Select, Move, Rotate or Scale, SHALL show which one is active, and SHALL draw the handles of the active tool at the first selected entity that has no selected ancestor while the scene can be changed (REQ-EDITOR-261).

## Rationale

The transform tools are the editor's way to place entities. The old interface has the same four tools on its main toolbar and draws the gizmo inside the scene with wgpu. The new interface keeps the choice in the Viewport pane, next to where the tool is used.

## Acceptance criteria

1. The controls at the top left of the Viewport pane (REQ-EDITOR-140) have the buttons Select, Move, Rotate and Scale; the active tool's button is drawn as selected and reports it to assistive technology. Move is active when the editor starts.
2. Clicking a tool's button makes it the active tool.
3. With Move, Rotate or Scale and a selection, the gizmo has three handles at the position of the first selected entity that has no selected ancestor (REQ-EDITOR-062), along the world axes, or along the axes of that entity when the user chose them (REQ-EDITOR-063): arrows for Move, rings for Rotate, lines ending in a square for Scale. REQ-EDITOR-026 drags each kind.
4. No handles are drawn, and a drag changes no transform, with the Select tool, with no selection, or in play mode (playing or paused) while the scene cannot be changed: the game plays in a window of its own, or the project names no program. While the game plays in the Viewport a drag of the session changes the transforms and sends them to the game at each frame (REQ-EDITOR-261); the Viewport shows the game then, with no gizmo (REQ-EDITOR-250).
5. The picture of the Move gizmo on a selected entity matches a stored snapshot.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/`, named `req_editor_025_*`; `req_editor_025_no_transform_drag_in_play_mode` in `crates/vibe-editor/tests/session/viewport.rs` checks that the session refuses a drag in play mode. The snapshot is `tests/snapshots/viewport_move_gizmo.png`.

`req_editor_025_no_gizmo_with_no_selection_or_while_paused` in `crates/vibe-editor/tests/viewport_tools/no_gizmo.rs` checks criterion 4 with no selection and while paused: no handle is drawn and a drag changes no transform.

## Notes

X is red, Y green and Z blue; the handle under the pointer, or being dragged, is drawn brighter. The handles are drawn with the egui painter over the texture of the rendered scene, projected with the camera's view-projection matrix, so that they need no GPU device and can be tested without a window. Their shapes and hit tests are those of the old gizmo (`crate::gizmo`), whose toolkit-free math is reused; its wgpu drawing is not. The gizmo is 0.15 times the distance from the camera to the entity long, so it keeps its size on screen; the old interface uses the distance from the camera to its focus point, so its gizmo grows or shrinks when the entity is far from that point. The keys Q, W, E and R are REQ-EDITOR-043.
