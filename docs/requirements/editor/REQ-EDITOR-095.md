# REQ-EDITOR-095: The viewport draws with the render settings of the project

| Field | Value |
|---|---|
| ID | REQ-EDITOR-095 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #681; ADR-0045 |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

The viewport SHALL draw the active scene with the render settings of the open project, as the game draws it, and SHALL say so when it cannot.

## Rationale

The viewport drew with settings of its own: shadows, and no indirect light, ambient occlusion or smoothing. The demo has all of them in the game, so the faces in the shade looked flat in the editor and not in the game, and what the user arranged was not what the player sees.

## Acceptance criteria

1. With a project whose file of render settings (REQ-RND-052) is readable, the viewport draws with the configuration of that file.
2. Once it has settled, the picture of the viewport with the overlays of REQ-EDITOR-071 turned off is the picture that `HeadlessRenderer` makes of the same scene from the same camera with the same configuration and the same number of pictures: they differ in no more than 0.5 % of their pixels by more than 2 levels of 255, for a scene with probes, ambient occlusion, contact shadows, reflections, bloom and temporal smoothing.
3. The viewport asks for new frames until the renderer has settled (REQ-RND-053), and then asks for none while nothing changes (REQ-EDITOR-005, criterion 4).
4. When the project has no file, the viewport draws with the engine's default settings, as a game that sets nothing does, and says in the message at the bottom of the picture (REQ-EDITOR-140) that the project has no render settings and where to make them.
5. When the file cannot be read, or describes a frame that the renderer refuses, the viewport draws with the engine's default settings and says why in that message.
6. A change of the settings in the editor is in the next picture.
7. Without a project, the viewport draws with the editor's own settings, with the shadows of the sun and of lamps.

## Verification

| Criterion | Test |
|---|---|
| 1, 2, 3 | `req_editor_068_the_picture_is_the_one_that_a_game_draws` in `crates/vibe-editor/tests/viewport_renderer.rs`: a project made by the editor, so with the settings of a new project; the viewport draws until it asks for no frame, and its picture is compared with that of `HeadlessRenderer` after the same number of pictures |
| 3 | `req_editor_005_idle_window_draws_no_frames` in `crates/vibe-editor/tests/window.rs` |
| 3 | `req_editor_095_a_new_scene_settles_while_the_probes_measured` in `crates/vibe-editor/tests/new_scene.rs`: File > New Scene while the probes of the scene before still measure settles within 2,000 pictures, the most that the probes, the looks for their surfaces (ADR-0191), the small steps of their light (ADR-0184), temporal smoothing and the preparation of the probes' scene take, and stays settled (issue #791); `req_editor_095_a_scene_without_surfaces_settles_while_the_probes_measured` there: so does that scene without its floor |
| 4, 5 | `req_editor_095_a_project_without_the_file_is_drawn_with_the_defaults_and_says_so` and `req_editor_095_a_frame_that_the_renderer_refuses_is_drawn_with_the_defaults` in `crates/vibe-editor/src/session/rendering.rs`; the message at the bottom of the picture by inspection of `crates/vibe-editor/src/shell/viewport/mod.rs` |
| 6 | `req_editor_096_a_change_is_written_and_drawn` in `crates/vibe-editor/src/session/rendering.rs`; the viewport configures its renderer from the session before each picture (`crates/vibe-editor/src/window/scene_picture.rs`) |
| 7 | `req_editor_095_without_a_project_the_editor_has_its_own_settings` |

The pictures of the demo's courtyard from the editor and from the game, from the same view, were compared by eye and by blocks of pixels in the pull request that implemented this requirement.
