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

Dropping a model file dragged from the Assets pane on the viewport SHALL add an entity for it at the point of the ground under the pointer, as one undo step, and dropping a scene file SHALL open that scene.

## Rationale

The old interface accepts the same drops: a scene file is opened, and a model becomes an entity with a `Mesh` component that names the file. It does so without checking the play state, so a model dropped during Play was lost when Stop restored the scene. Since ADR-0115 Stop keeps the changes of a Play in the Viewport, and a model can be dropped then.

## Acceptance criteria

1. Model and scene tiles of the Assets pane can be dragged; tiles of folders, images and other files cannot.
2. A model (`.gltf`, `.glb`) dropped on the viewport adds an entity named after the file, without its extension, where the ray under the pointer meets the plane Y = 0.
3. Undo removes the added entity.
4. A scene (a file whose name ends in `.vscene`, REQ-EDITOR-060) dropped on the viewport is opened and becomes the active scene.
5. In play mode, while the scene cannot be changed (REQ-EDITOR-261), a dropped model adds nothing, and the console says why. While the game plays in the Viewport the model is added to the scene, and reaches the running game (REQ-EDITOR-264).

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/`, named `req_editor_030_*`, drag a tile of a project made in a temporary directory onto the viewport. `req_editor_030_a_model_is_added_as_one_step_but_not_during_play` in `crates/vibe-editor/tests/session/viewport.rs` drives the operation of the session. That tiles of folders and images cannot be dragged (criterion 1) is checked by `req_editor_030_tiles_of_folders_and_images_cannot_be_dragged`.

## Notes

When the ray meets the ground behind the camera or more than 100 units away, the entity is placed 5 units in front of the camera along the ray, as in the old interface. The components of the entity are stated by REQ-SCENE-010 to REQ-SCENE-012: a `Mesh` whose source names the file by a path relative to the project folder, and no `Material`. A model can therefore be added only while a project is open. Images are not accepted, as in the old interface.
