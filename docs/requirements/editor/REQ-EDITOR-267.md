# REQ-EDITOR-267: During Play in the Viewport, the settings of the scene and the render settings of the project reach the game

| Field | Value |
|---|---|
| ID | REQ-EDITOR-267 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #922; ADR-0115, step 3; ADR-0120 |
| Crates | `vibe-editor` |

## Requirement

While Play shows the game in the Viewport, the editor SHALL send the game, with the edit of each change of the scene, Undo and Redo, the settings of the scene that the change changed (REQ-SCENE-049), and SHALL send the render settings of the project to the game each time the Project Settings change them; with the game in a window of its own, a change of the render settings SHALL give a notice that the game gets them at the next Play.

## Rationale

ADR-0115 decided that the scene's ambient light and fog travel in `Edit` as settings of the scene, and that a change of the project's render settings sends `ToGame::RenderChoices`. Tuning the fog, the light of a scene or the frame of the renderer (bloom, shadows, smoothing) is judged in the game's picture; before, the editor's change reached the game only at the next Play, and a change of a setting of the scene was a warning in the game.

## Acceptance criteria

1. Changing the fog's density sends an edit whose `settings` has the fog whole and whose `changed` is empty; a change of the ambient light sends the ambient light; Undo sends the value before.
2. Deleting the entity that carries the settings sends its id in `removed` and `null` for each setting.
3. Each change of the render settings during Play reaches the game as `RenderChoices`, in its order, at once.
4. Render settings changed before the game said hello are sent after the hello, the last of them.
5. With the game in a window of its own, a change of the render settings is written to the project and a notice says that the game gets it at the next Play.

## Verification

| Criterion | Verification |
|---|---|
| 1, 2, 3, 5 | `req_editor_267_*` in `crates/vibe-editor/tests/play_game/live_settings.rs`, with a game that writes what it gets |
| 4 | By inspection of `ViewportGame::send_render_choices` and `ViewportGame::follow` in `crates/vibe-editor/src/session/viewport_game.rs`, as the edits before the hello (REQ-EDITOR-261) |

The game's side is REQ-CORE-023. The whole is judged with screenshots of the editor playing the demo's Courtyard: the fog made denser, then bloom turned off and on again.
