# REQ-EDITOR-068: The viewport draws the scene with the engine's renderer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-068 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #125 |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

The viewport SHALL draw the active scene with the renderer that a game uses, from the editor's camera: each entity with the mesh and the material that a game draws it with, lit by the lights of the scene, under its sky.

## Rationale

Before, the editor drew the scene with a small renderer of its own. Every enabled entity was a unit cube in one flat colour under a fixed light, whatever its `Mesh`, its model file, its textures, the lights of the scene or its sky. A light, a camera or an empty entity was a cube as well, and a plane or a sphere from the Create menu looked like a cube. What the user arranged in the editor was therefore not what the game showed, and a change of a material, a light or the sky showed nothing in the viewport.

## Acceptance criteria

1. With the overlays of REQ-EDITOR-071 turned off, the picture of the viewport is the picture that `HeadlessRenderer` makes of the same scene, at the same size, with the same renderer configuration and a scene camera with the same position, rotation, field of view and near and far planes as the editor's camera. The two pictures differ in no more than 0.5 % of their pixels by more than 2 levels of 255 in any channel.
2. Criterion 1 holds for a scene with the primitives Cube, Plane and Sphere, a `Mesh` from a model file with textured materials, a directional light, a point light and a sky.
3. An entity is drawn only when a game would draw it: an entity without a `Mesh`, such as a light, a camera or an empty entity, adds nothing to the picture of the scene; a disabled entity adds nothing.
4. A change of the scene by any operation of the editor (Inspector, gizmo, Hierarchy, Create menu, undo, redo, opening another scene tab) is in the picture of the next frame.
5. A scene that has no light is drawn lit by a light of the editor, so that its meshes can be seen. The light is not part of the scene: it is not saved, it is not in the Hierarchy, and it is gone as soon as the scene has a light of its own.
6. When nothing changes, the editor presents no new frame (REQ-EDITOR-005, criterion 4), and the picture it shows then is the one that criterion 1 compares, after the frames that the renderer's temporal effects need to settle.
7. A `Mesh` whose model file cannot be read leaves its entity out of the picture and puts a message that names the file in the Console; the rest of the scene is drawn.

## Verification

Tests on a GPU or a software driver with no window, in `crates/vibe-editor/tests/viewport_renderer.rs`, named `req_editor_068_*`. They draw with `ViewportTarget`, as the window does, and read the picture back.

| Criterion | Test |
|---|---|
| 1, 2 | `req_editor_068_the_picture_is_the_one_that_a_game_draws` compares the picture with that of `HeadlessRenderer`, pixel by pixel |
| 3 | `req_editor_068_an_entity_without_a_mesh_and_a_disabled_one_add_nothing` |
| 4 | `req_editor_068_each_operation_is_in_the_next_picture`: after each operation the picture is another one, and equals that of a fresh viewport |
| 5 | `req_editor_068_a_scene_without_a_light_is_lit_and_stays_without_one` |
| 6 | `req_editor_005_idle_window_draws_no_frames` in `tests/window.rs`, with the engine's renderer in the window. The test of criterion 1 draws until the viewport asks for no more frames (REQ-EDITOR-095), compares that picture, and checks that the next one is the same |
| 7 | `req_editor_068_a_model_that_cannot_be_read_is_named_in_the_console` |

`req_editor_068_the_pane_shows_the_picture_unchanged` in `tests/viewport_tools/overlays.rs` checks that the window shows the colours of the picture as they are. `req_editor_068_the_camera_of_the_engine_sees_what_the_camera_of_the_editor_sees` in `src/window/scene_picture.rs` compares the two cameras.

## Notes

The scene is drawn by `SceneRenderer` (REQ-RND-036, ADR-0018) on the editor's device, which is requested with `RenderContext::request_device`. `crates/vibe-editor/src/window/scene_picture.rs` gives it the document and the camera before each picture.

The light of criterion 5 is the one that the engine gives to every scene without a light, also in a game. The editor adds none of its own, so criterion 1 holds for such a scene too.

A scene that a game refuses, such as one with a parent that is not in it or an instance whose file cannot be read, is still shown: the viewport draws a copy of the document without the broken part, and the Console says what the mistake is. `req_editor_068_a_scene_that_a_game_refuses_is_shown_with_a_message` checks it.

A model file is read once. A file that another program changes while the editor runs is drawn as it was.

The editor's camera has no exposure or post-processing of its own: the configuration is the render settings of the open project (REQ-EDITOR-095, ADR-0045), and without a project the default `RenderConfig` with the shadows of the sun and of lamps (`viewport_config` in `crates/vibe-editor/src/session/rendering.rs`), so that a light that casts shadows casts them in the viewport (issue #658). The exposure is that of the scene's active camera (REQ-RND-047). The test of criterion 1 draws with the settings of a new project, which have probes, ambient occlusion, contact shadows, reflections, bloom and temporal smoothing.

The work is tracked in issue #321.
