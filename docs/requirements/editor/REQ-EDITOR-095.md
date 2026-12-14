# REQ-EDITOR-095: The viewport draws with the render settings of the project

| Field | Value |
|---|---|
| ID | REQ-EDITOR-095 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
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
4. When the project has no file, the viewport draws with the engine's default settings, as a game that sets nothing does, and says above the picture that the project has no render settings and where to make them.
5. When the file cannot be read, or describes a frame that the renderer refuses, the viewport draws with the engine's default settings and says why above the picture.
6. A change of the settings in the editor is in the next picture.
7. Without a project, the viewport draws with the editor's own settings, with the shadows of the sun and of lamps.

## Verification

Tests on a GPU or a software driver, `req_editor_095_*` in `crates/vibe-editor/tests/viewport_renderer.rs`, and the unit tests `req_editor_095_*` of `crates/vibe-editor/src/session/rendering.rs`.

The pictures of the demo's courtyard from the editor and from the game, from the same view, are compared by eye in the pull request.
