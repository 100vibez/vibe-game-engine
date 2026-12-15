# REQ-EDITOR-029: The viewport has the play controls

| Field | Value |
|---|---|
| ID | REQ-EDITOR-029 |
| Area | Editor |
| Priority | Medium |
| Status | Superseded |
| Source | Issue #72; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Viewport pane SHALL offer Play, Pause and Stop, each enabled only when it can act, and SHALL show whether the scene is being edited, playing or paused.

## Rationale

The old interface has these buttons on its main toolbar, with a text that shows the state. The new interface puts them in the Viewport pane's toolbar, next to the tools.

## Acceptance criteria

1. With no scene open, Play is disabled; while editing, Pause and Stop are disabled.
2. Play enters play mode: the pane shows "Playing", Play is disabled, Pause and Stop are enabled.
3. Pause shows "Paused" and its button becomes Resume; Resume returns to "Playing".
4. Stop returns to editing and the pane shows "Editing".

## Verification

`req_editor_029_play_pause_resume_and_stop` in `crates/vibe-editor/tests/viewport_tools/`. What Stop restores is verified by `req_editor_001_stop_restores_scene_selection_and_camera` in `crates/vibe-editor/tests/session/main.rs`.

## Notes

Superseded by REQ-EDITOR-101 (issue #664): the play controls moved to the top bar as icons whose fill shows the state, and the frame of play mode around the Viewport (REQ-EDITOR-102) says the state in words. The test named below was replaced by `req_editor_101_*` in `crates/vibe-editor/tests/top_bar.rs`.

Play takes a snapshot of the scene, its selection and the camera, and Stop puts them back, but for the changes of a Play in the Viewport (REQ-EDITOR-262). When the project names the program of its game, Play also starts it and Stop ends it (REQ-EDITOR-078, REQ-EDITOR-079); while the program runs, Pause is disabled, because another program cannot be paused, and Play is disabled. Stop is also enabled while editing when a program writes the component types (REQ-EDITOR-081), to cancel it. In play mode the viewport changes no entity while the scene cannot be changed: it draws no gizmo (REQ-EDITOR-025) and refuses a dropped model (REQ-EDITOR-030). While the game plays in the Viewport the scene can be changed, the changes reach the game, and Stop keeps them (REQ-EDITOR-261, REQ-EDITOR-262; ADR-0115). A click still selects, and the camera still moves; Stop puts back the selection and the camera from before Play. The other panes and the menus are not restricted by this requirement. The keys are F5, F6 and Shift+F5 (REQ-EDITOR-050).
