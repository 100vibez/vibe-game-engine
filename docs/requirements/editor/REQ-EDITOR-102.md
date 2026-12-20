# REQ-EDITOR-102: In play mode the Viewport has a frame of the play colour that says the state

| Field | Value |
|---|---|
| ID | REQ-EDITOR-102 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #664; `docs/editor/design.md`, "Top bar and play controls" |
| Crates | `vibe-editor` |

## Requirement

In play mode the Viewport pane SHALL have a frame of `state.play` with a tab that says whether the game is starting, playing or paused, or why no game runs, and the rest of the editor SHALL keep its colours.

## Rationale

In play mode the scene cannot be changed and Stop puts it back as it was, but while the game plays in the Viewport, whose changes reach the game and stay (REQ-EDITOR-261, REQ-EDITOR-262). A user who looks at the Viewport, not at the top bar, has to see that at once; the editors of shipped engines mark play mode around the view. The game plays in the Viewport (ADR-0076), or in a window of its own when the preferences say so (REQ-EDITOR-250), so the tab also says when it is played elsewhere. The whole editor is not tinted: a tint changes the colours that the user judges in the picture.

## Acceptance criteria

1. In play mode a line of 2 points of `state.play` runs inside the edges of the Viewport pane, over the picture; while editing there is none.
2. Above the right end of the frame, in the pane's tab strip, a tab of `state.play` shows in `text.on-kind` the icon of Play (Pause while paused) and says "Starting the game" while the game is built and started, "Playing in the game's window" while the program of the game runs in a window of its own, and "Playing · Edits reach the game" while the game plays in the Viewport (REQ-EDITOR-261). In play mode without a game ([REQ-EDITOR-277](REQ-EDITOR-277.md)) it says "No project open" when no project is open and "No game program" when the project names no program, and "Paused · No project open" or "Paused · No game program" while paused, the only play mode that can be paused; it never says "Playing" then. Its text is a label that assistive tools read.
3. Nothing else of the editor changes its colours in play mode.

## Verification

`req_editor_102_*` in `crates/vibe-editor/tests/top_bar.rs` checks the text of the tab in each state, and that there is no tab while editing; `req_editor_277_play_guidance_*` in `crates/vibe-editor/tests/play_guidance.rs` checks it in play mode without a game, active and paused; `req_editor_086_play_shows_that_the_game_starts_and_then_runs` in `crates/vibe-editor/tests/play_game/progress.rs` checks it while the game starts and runs in its window, and `req_editor_251_252_*` in `crates/vibe-editor/tests/play_game/viewport.rs` while it plays in the Viewport. The frame is in the snapshot `top_bar_play_mode` and is judged by eye with screenshots of the real editor.
