# REQ-EDITOR-086: Play shows that the game is starting, cannot be pressed twice, and says when the window of the game shows a picture

| Field | Value |
|---|---|
| ID | REQ-EDITOR-086 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #659; `docs/decisions/ADR-0042-play-and-build-show-their-progress.md` |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

From Play until the window of the game shows its first picture, the Play button SHALL show that the game is starting and SHALL not start another; and when the window shows its first picture, the editor SHALL say that the game runs.

## Rationale

Play entered play mode at once and said "Playing" while Cargo still compiled; nothing said when the game had started (issue #659). The game runs in a process of its own (ADR-0033), so it has to tell the editor.

## Acceptance criteria

1. A game made with `Game` whose environment has `VIBE_REPORT_SHOWN` (`vibe_engine::REPORT_SHOWN`), not empty, writes `vibe_engine::SHOWN_LINE` once on its standard output, on a line of its own, after its renderer has presented its first picture. Without the variable it writes nothing.
2. The editor sets the variable for the run of Play that plays the scene and for Run Build, and removes it from the other runs of the program.
3. While Play waits for the line, the Play button of the top bar (REQ-EDITOR-101) shows a spinner in place of its icon, is shown on, and a click on it does nothing; the frame of play mode says "Starting the game" (REQ-EDITOR-102). `EditorSession::game_starting` is true.
4. When the line arrives, Play, or Run Build, ends well: the Console says "The game runs in its own window", the card says "The game is running", the frame of play mode says "Playing in the game's window", and the line itself is not shown in the Console.
5. A game that ends before the line arrives ends the task: as failed, with its exit status, when it did not end well; with "The game ended before its window opened" otherwise.

## Verification

Tests named `req_editor_086_*`: in `crates/vibe-engine/src/game/shown.rs` for the line and a game without a picture; in `crates/vibe-editor/src/session/activity.rs` for the reading of the line; in `crates/vibe-editor/tests/play_game/progress.rs` with a small program that writes the line when the variable is set, for criteria 2 to 5, the button through the shell. That the demo writes the line when its window shows the courtyard is checked by hand, in the screenshots of the pull request.
