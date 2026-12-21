# REQ-EDITOR-071: The grid, the selection and the gizmo are drawn over the engine's picture

| Field | Value |
|---|---|
| ID | REQ-EDITOR-071 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #125 |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL draw its overlays, the grid, the mark of the selection, the markers of entities that draw nothing and the gizmo, together with the picture of the scene that the engine's renderer makes (REQ-EDITOR-068), without changing that picture where no overlay is, and without putting any overlay into the scene or into what a game draws.

## Rationale

The editor's own renderer drew the grid and the cubes with one depth buffer, and marked a selected entity by making its colour brighter. Now that the engine draws the scene (REQ-EDITOR-068), the colour of an entity is that of its material and cannot be used as the mark; the grid has to be hidden by what stands in front of it; and an entity that the engine draws nothing for, such as a light, a camera or an empty entity, has to stay visible and selectable.

## Acceptance criteria

1. The grid is drawn on the plane Y = 0 (in an orthographic view from the front or a side, across the axis of the view: REQ-EDITOR-180), and the parts of it behind an opaque mesh are hidden: with a cube above the grid between it and the camera, the pixels of the cube are those of the picture without the grid.
2. The grid is not lit or tone-mapped by the renderer: its lines have the same colour in a scene with or without lights.
3. A selected entity is marked by an outline along the edge of its drawn shape, in the editor's colour of the selection. The pixels inside the shape are those of the picture without a selection; the outline is visible, fainter, where the shape is partly hidden by another mesh. Its width, and the gaps it closes, are REQ-EDITOR-240.
4. An enabled entity that draws nothing in the scene picture (no `Mesh`), and holds nothing that draws (REQ-EDITOR-149), qualifies for a marker at its world position (REQ-EDITOR-069), drawn over the scene, smaller and fainter far away and dimmed where the scene hides it (REQ-EDITOR-157). Lights, cameras and other entities have markers that can be told apart (REQ-EDITOR-147). The marker of a selected entity has a ring in the colour of the selection. REQ-EDITOR-286 governs stacking, clearance and access to omitted markers.
5. The gizmo is drawn over the scene, the grid and the markers, and is never hidden by a mesh (REQ-EDITOR-025).
6. Outside selectable stack badges (REQ-EDITOR-286), a click selects the nearest entity whose drawn mesh, at its world transform, or whose marker is under the pointer (REQ-EDITOR-024); a click on a handle of the gizmo does not change the selection.
7. In play mode the gizmo and the markers are not drawn and the mark of the selection stays.
8. A grid button in the controls of the viewport (REQ-EDITOR-140) turns the grid on and off, and REQ-EDITOR-068, criterion 1 is checked with the grid off and no selection.
9. A game that loads the scene saved by the editor draws the same picture as before the overlays existed: the overlays add no entity, component or setting to the scene.

## Verification

GPU tests with no window in `crates/vibe-editor/tests/viewport_renderer/overlays.rs` and tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/overlays.rs`, named `req_editor_071_*`.

| Criterion | Test |
|---|---|
| 1 | `req_editor_071_a_mesh_hides_the_grid_behind_it` |
| 2 | `req_editor_071_the_grid_has_the_same_colour_in_any_light` |
| 3 | `req_editor_071_the_selection_has_an_outline` |
| 4 | `req_editor_071_an_entity_without_a_mesh_has_a_marker`, in the picture of the whole window, because the markers are drawn with the egui painter |
| 5 | `req_editor_071_the_gizmo_is_over_the_mesh_and_the_marker` |
| 6 | `req_editor_071_a_click_selects_the_nearest_mesh_or_marker`, `req_editor_071_a_click_follows_the_triangles_of_a_mesh`, `req_editor_071_a_model_is_hit_where_its_file_has_triangles`, and the unit tests `req_editor_071_*` in `crates/vibe-editor/src/shapes.rs`. The handles: `req_editor_024_a_click_on_a_handle_keeps_the_selection` |
| 7 | `req_editor_071_play_mode_has_no_markers`; the outline in play mode is in the test of criterion 3, the gizmo in `req_editor_025_no_gizmo_with_no_selection_or_while_paused` |
| 8 | `req_editor_071_the_grid_button_turns_the_grid_on_and_off`; the tests of REQ-EDITOR-068 draw with the grid off |
| 9 | `req_editor_071_the_overlays_put_nothing_into_the_scene` |

The snapshot `tests/snapshots/viewport_move_gizmo.png` shows the engine's picture with the outline and the gizmo.

## Notes

The grid and the outline are drawn by the editor into the engine's finished picture, with depth textures of the editor's own at the size of the picture. `SceneRenderer::draw_depth` fills one with the scene, for the grid and for the hidden parts of the outline, and `SceneRenderer::draw_depth_of` another with the selection alone, the mask of the outline (REQ-RND-037, ADR-0020, ADR-0096). The grid counts as a little nearer than it is, so that it is seen on a floor that lies in its plane, and there its lines keep to the floor's brightness (REQ-EDITOR-180, criterion 8). How the grid's lines are drawn is REQ-EDITOR-180. It is drawn over transparent things, which are not in the depth.

The markers and the gizmo are drawn with the egui painter, so they need no GPU device.

An enabled entity also has a marker when it has a `Mesh` and the picture does not show it because its file cannot be read, or because it is a primitive without a `Material`, which a game does not draw. Without a marker it could not be selected in the viewport.

The hit test reads the triangles of a model from its file. A hole that a texture cuts into a material counts as a part of the mesh. An instance of another scene has a marker and no outline.

The Grid button is not saved in the preferences.

The work is tracked in issue #321.
