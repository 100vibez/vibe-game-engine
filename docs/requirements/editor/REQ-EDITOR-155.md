# REQ-EDITOR-155: The end of Play, Build and the other tasks of the game is a toast

| Field | Value |
|---|---|
| ID | REQ-EDITOR-155 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #669; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0070-tasks-in-the-status-bar-and-toasts.md` |
| Crates | `vibe-editor` |

## Requirement

When Play, Build, Run Build or Update Game Components ends, the editor SHALL say how it ended in a toast: success when the game shows its window or the work is done, information when it was cancelled or the game ended before its window opened, and an error with the first error when it failed.

## Rationale

The card of ADR-0042 said how a task ended; with the progress in the status bar (REQ-EDITOR-150), the end is a toast like the end of any work (ADR-0070).

## Acceptance criteria

1. The game shows its first picture: success, "The game is running", and where it plays: "It plays in the Viewport after \<time>. Stop ends it", or "It plays in its own window after \<time>. Stop ends it" when Play in a Window is on or for Run Build (REQ-EDITOR-250).
2. Build is done: success, "Build complete", "Built into Build/ in \<time>", with "Show in folder" to the folder of the build. Update Game Components is done: success, "Game components updated".
3. Cancelled: information, "\<task> cancelled", "Stopped after \<time>". The game ended by itself before its window opened: information, "The game ended", with the sentence of the end.
4. Failed: error, "\<task> failed", the reason as the line, the first error and its place in a box of Mono text in `state.error` (REQ-EDITOR-087), and "Show in Console" to the entry of that error.

## Verification

Tests named `req_editor_155_*` in `crates/vibe-editor/src/session/task_toasts.rs`; through the shell in `crates/vibe-editor/tests/play_game/progress.rs` (`req_editor_150_the_status_bar_cancels_play`, `req_editor_087_show_in_console_reveals_the_first_error`, `req_editor_086_the_play_button_says_that_the_game_starts`).
