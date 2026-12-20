# REQ-EDITOR-250: Play shows the game in the Viewport, or in a window of its own when the preferences say so

| Field | Value |
|---|---|
| ID | REQ-EDITOR-250 |
| Area | Editor |
| Priority | High |
| Status | Accepted |
| Source | Issue #859; ADR-0076, step 2; ADR-0103 |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

Play SHALL start the program of the game with the editor's channel (`VIBE_EDITOR_CHANNEL`, REQ-CORE-019) and show the frames of the game in the Viewport, one on each frame of the editor, at the game picture’s size and the Viewport’s pixel ratio, with the editor's interface drawn over it; with the preference "Play in a Window" it SHALL start the game in a window of its own, as before. A game that ends or crashes SHALL end play mode with a message in the Console.

## Rationale

A review of the editor found that the game running in a window of its own is what most hurts it next to shipped editors: they show the running game in their view of the scene, with their controls around it (ADR-0076). The game stays in a process of its own, so that a crash of the game is not a crash of the editor with the user's unsaved scenes. Some games need their own window, for example to run in full screen, so the window stays as a choice.

## Acceptance criteria

1. Play, with the default preferences, starts the game with the channel; the game connects, and the editor tells it the positive pixel size of the picture, using the whole pane when the strip is hidden ([REQ-EDITOR-278](REQ-EDITOR-278.md), criteria 1–3 and 6) and the pixels to a point, and again when they change.
2. The Viewport shows the game’s frames in that picture area. Until a frame at the requested size is shown, stretch the last displayed frame over the current picture area. The first frame ends the start of Play with the notice "The game plays in the Viewport: its first picture came N s after Play".
3. The frame of play mode, the statistics, menus and toasts are drawn over the game; the editor's own picture of the scene, its camera and its markers are not, while the game plays in the Viewport. Its gizmo, the outline of the selection and picking are drawn over the game while the editor has the input (REQ-EDITOR-273, ADR-0130).
4. The Viewport shows one frame of the game on each frame of the editor, the oldest that waits first, and returns it (`Taken`), so that the game can draw into its slot; frames of a set that the game replaced are returned unread.
5. With "Play in a Window" (Settings menu of the top bar, saved in the preferences as `play.in_window`), Play starts the game without the channel and with `VIBE_REPORT_SHOWN`, as before.
6. A game that ends, or crashes, while it plays in the Viewport ends play mode; a crash is an error in the Console with the exit status and the game's error output. The channel is closed and the file of the frames removed.
7. Stop ends the game and closes the channel.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | Planned layout and resize checks in [REQ-EDITOR-278](REQ-EDITOR-278.md#verification) |
| 1, 7 | `req_editor_250_play_starts_the_game_for_the_viewport_with_the_channel` in `crates/vibe-editor/tests/play_game/viewport.rs` |
| 2 | `req_editor_250_the_viewport_shows_the_frames_of_the_game` (needs a GPU) |
| 5 | `req_editor_250_play_in_a_window_starts_the_game_without_the_channel`, `req_editor_250_settings_chooses_play_in_a_window` in `tests/top_bar.rs`, `req_editor_250_preferences_without_the_section_play_in_the_viewport` in `src/preferences/play.rs`, and the tests of REQ-EDITOR-084 and REQ-EDITOR-086, which play in a window |
| 6 | `req_editor_250_a_game_that_crashes_in_the_viewport_ends_play_with_a_message` |
| 3, 4 | Inspection of `crates/vibe-editor/src/shell/viewport/game_view.rs` and `crates/vibe-editor/src/session/viewport_game.rs`, and screenshots of the editor playing the demo |
