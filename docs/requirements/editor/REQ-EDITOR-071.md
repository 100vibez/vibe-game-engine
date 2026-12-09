# REQ-EDITOR-071: The grid, the selection and the gizmo are drawn over the engine's picture

| Field | Value |
|---|---|
| ID | REQ-EDITOR-071 |
| Area | Editor |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #125 |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL draw its overlays, the grid, the mark of the selection, the markers of entities that draw nothing and the gizmo, together with the picture of the scene that the engine's renderer makes (REQ-EDITOR-068), without changing that picture where no overlay is, and without putting any overlay into the scene or into what a game draws.

## Rationale

Today the grid and the cubes are drawn in one pass of the editor's own renderer, with one depth buffer, and a selected entity is marked by making its colour brighter (`EntityRenderer::prepare`). The gizmo is drawn with the egui painter over the texture of the pane (REQ-EDITOR-025). Once the engine draws the scene, the colour of an entity is that of its material and cannot be used as the mark; the grid has to be hidden by what stands in front of it; and an entity that the engine draws nothing for, such as a light, a camera or an empty entity, has to stay visible and selectable.

## Acceptance criteria

1. The grid is drawn on the plane Y = 0 as today, and the parts of it behind an opaque mesh are hidden: with a cube above the grid between it and the camera, the pixels of the cube are those of the picture without the grid.
2. The grid is not lit or tone-mapped by the renderer: its lines have the same colour in a scene with or without lights.
3. A selected entity is marked by an outline along the edge of its drawn shape, in the editor's colour of the selection. The pixels inside the shape are those of the picture without a selection; the outline is visible where the shape is partly hidden by another mesh.
4. An enabled entity that draws nothing in the scene picture (no `Mesh`) is shown by a marker of constant size on screen at its world position (REQ-EDITOR-069), drawn over the scene. Lights, cameras and other entities have markers that can be told apart. The marker of a selected entity is drawn in the colour of the selection.
5. The gizmo is drawn over the scene, the grid and the markers, and is never hidden by a mesh (REQ-EDITOR-025).
6. A click selects the nearest entity whose drawn mesh, at its world transform, or whose marker is under the pointer (REQ-EDITOR-024); a click on a handle of the gizmo does not change the selection.
7. In play mode the gizmo and the markers are not drawn and the mark of the selection stays.
8. A Grid button in the toolbar of the viewport turns the grid on and off, and REQ-EDITOR-068, criterion 1 is checked with the grid off and no selection.
9. A game that loads the scene saved by the editor draws the same picture as before the overlays existed: the overlays add no entity, component or setting to the scene.

## Verification

GPU tests with no window in `crates/vibe-editor/tests/viewport_renderer.rs`, named `req_editor_071_*`, for criteria 1 to 4 and 9: they compare the picture with and without the grid, the selection and the markers, pixel by pixel in the named regions, and compare the saved scene with the scene before. Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/`, named `req_editor_071_*`, for criteria 5 to 8. The snapshot `tests/snapshots/viewport_move_gizmo.png` is made again with the engine's picture.

## Notes

The grid needs the depth of the scene for criterion 1. The engine's depth buffer is at the render size, which can be smaller than the size of the picture (#315), and its picture is jittered while temporal anti-aliasing is on. The grid is either drawn by the editor into the engine's picture with a depth buffer at the size of the picture, or the engine offers a pass for overlays; that choice belongs to the implementing pull request and may need a decision record if it adds to the engine's render graph.

The outline of criterion 3 needs to know which pixels belong to the selected entities. The gizmo and the markers of criterion 4 can be drawn with the egui painter, like the gizmo today, so that they need no GPU device and can be tested with `egui_kittest`.

The Grid button of criterion 8 is new; it is not saved in the preferences.

This depends on REQ-EDITOR-068. It changes REQ-EDITOR-061 (criterion 1, the brightening) and REQ-EDITOR-024 (criterion 5, the cube); the implementing pull request updates them.

The work is tracked in issue #321.
