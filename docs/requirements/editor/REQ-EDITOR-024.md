# REQ-EDITOR-024: A click in the viewport selects the entity under the pointer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-024 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #72; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

Outside the stack badges of REQ-EDITOR-286, a click in the viewport SHALL select the nearest enabled entity whose drawn mesh or marker is under the pointer, or clear the selection when there is none, and with Ctrl (Cmd on macOS) SHALL add that entity to the selection or remove it.

## Rationale

Selecting what one sees is the most direct way to choose what the other tools act on. The old interface tests a box around the entity's position that follows its scale but not its rotation, and it also tests disabled entities, which are not drawn, so an invisible entity can be clicked and the visible part of a rotated one can be missed (issue #47). It has no way to add to the selection from the viewport. Ctrl + click works as in the Hierarchy (REQ-EDITOR-007).

## Acceptance criteria

1. A click on an entity selects that entity only. A selectable stack badge opens the chooser before any mesh or sprite underneath can be picked (REQ-EDITOR-286).
2. A click where no entity is clears the selection.
3. Ctrl + click (Cmd on macOS) on an entity adds it to the selection, or removes it when it is selected; on no entity it leaves the selection as it is.
4. A click with Alt held does not change the selection: Alt is for the camera (REQ-EDITOR-004).
5. The test follows the mesh as it is drawn, with the entity's position, rotation and scale, or the marker of an entity that draws nothing (REQ-EDITOR-071); a disabled entity cannot be selected.
6. A click on a handle of the gizmo (REQ-EDITOR-025) does not change the selection.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/`, named `req_editor_024_*`. They project points of the scene to the pane with the session's camera and click there. The meshes and the markers are tested by `req_editor_071_*`.

## Notes

The selection is changed when the button is released without moving, not when it is pressed as in the old interface, so that a press can start a drag. Like the drawing of the viewport, the test places each mesh at the entity's world transform, which combines its own transform with those of its ancestors (REQ-EDITOR-069). An entity below a disabled one is not drawn and cannot be selected, and neither can one that the viewport had to leave out (REQ-EDITOR-070).
