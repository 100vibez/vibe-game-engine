# REQ-EDITOR-030: A model or scene dropped from the Assets pane on the viewport is added or opened

| Field | Value |
|---|---|
| ID | REQ-EDITOR-030 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #72; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

Dropping a model file dragged from the Assets pane on the viewport SHALL add an entity for it on the surface under the pointer, falling back to the ground in 3D (REQ-EDITOR-279), as one undo step, and dropping a scene file SHALL open that scene.

## Rationale

The old interface accepts the same drops: a scene file is opened, and a model becomes an entity with a `Mesh` component that names the file. It does so without checking the play state, so a model dropped during Play was lost when Stop restored the scene. Since ADR-0115 Stop keeps the changes of a Play in the Viewport, and a model can be dropped then.

## Acceptance criteria

1. Model and scene tiles of the Assets pane can be dropped on the viewport. Folders cannot be dragged. An image or another asset can be dragged onto a folder (REQ-EDITOR-276); dropped on the viewport it changes nothing.
2. A model (`.gltf`, `.glb`) dropped on the viewport adds an entity named after the file, without its extension, on the nearest drawn mesh in 3D (REQ-EDITOR-279), falling back to the plane Y = 0. In 2D use Z = 0 (REQ-EDITOR-148).
3. Undo removes the added entity.
4. A scene (a file whose name ends in `.vscene`, REQ-EDITOR-060) dropped on the viewport is opened and becomes the active scene.
5. In play mode, while the scene cannot be changed (REQ-EDITOR-261), a dropped model adds nothing, and the console says why. While the game plays in the Viewport, a drop waits for the game as in REQ-EDITOR-279, criterion 9. A successful drop adds the model to the scene and reaches the running game (REQ-EDITOR-264).

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/`, named `req_editor_030_*`, drag a tile of a project made in a temporary directory onto the viewport. `req_editor_030_a_model_is_added_as_one_step_but_not_during_play` in `crates/vibe-editor/tests/session/viewport.rs` drives the operation of the session. That the viewport takes no folders and images (criterion 1) is checked by `req_editor_030_the_viewport_takes_no_folders_and_images`.

For criteria 2 and 5, `crates/vibe-editor/tests/play_game/game_tools/surface.rs` covers the viewport with a game running. The tests prefixed `req_editor_279_` are `only_last_drop_lands_on_the_game_surface_even_after_focus_changes`, `stop_switch_and_expiry_discard_pending_answers` and `game_input_and_absent_camera_refuse_before_a_request`. In `tests/viewport_tools/surface.rs`, `req_editor_279_drop_on_locked_wall_turns_once` covers the mesh hit and undo.

## Notes

On a miss in 3D, if the ground is not ahead of the camera or is 100 units or more away along the ray, the entity is placed 5 units in front of the camera along the ray, as in the old interface. The components of the entity are stated by REQ-SCENE-010 to REQ-SCENE-012: a `Mesh` whose source names the file by a path relative to the project folder, and no `Material`. A model can therefore be added only while a project is open. Images are not accepted, as in the old interface.
