# REQ-EDITOR-150: Long work shows in the status bar with its stage, units, a bar, the time and Cancel

| Field | Value |
|---|---|
| ID | REQ-EDITOR-150 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #669; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0070-tasks-in-the-status-bar-and-toasts.md` |
| Crates | `vibe-editor` |

## Requirement

While Play, Build, Run Build, Update Game Components or work in the background runs, the status bar SHALL show the first of them with a spinner, its stage in words, the units done of the planned when they are known, a bar, the time since it started, and a button that cancels it when it can be cancelled, without opening a modal dialog.

## Rationale

Long work said only in a card over the Viewport, for Play and Build, and nowhere for the pictures of the assets (ADR-0042). Shipped editors show all long work in one place at the edge of the window, and keep the scene free (`docs/editor/design.md`, "Notifications and progress"; ADR-0070).

## Acceptance criteria

1. `EditorSession::tasks` lists the task of the program of the game first, then the work in the background in the order it started; each has a name, a stage in words, what it works on, its units, the time since it started and whether it can be cancelled.
2. The status bar shows, from the left, a spinner, the stage in Small text, what the task works on when it reports something (secondary text, cut with … and whole in its tooltip), the units as `112 / 240` in Mono, a bar of 140 points full to the share of the task (moving without an end while it is not known), the time as a clock (`0:42`), and Cancel, named "Cancel \<name>", for a task that can be cancelled. A task that cannot be cancelled has no Cancel. The share of a task is that of its units, except for Import, whose share is that of its bytes (REQ-EDITOR-284).
3. Cancel of the task of the game does what Stop does (REQ-EDITOR-084); Cancel of work in the background takes it out of the list, `task_runs` then says that it does not run, and a toast says that it was cancelled.
4. The pictures of the assets are work in the background named "Thumbnails" that cannot be cancelled, listed once pictures have been in work for half a second and until none is.
5. While a task runs, the panes, the menus and the toolbar take input: no long work opens a modal dialog.

## Verification

Tests named `req_editor_150_*`: in `crates/vibe-editor/src/session/tasks.rs` and `crates/vibe-editor/src/shell/assets/progress.rs` for criteria 1 and 4, in `crates/vibe-editor/tests/notifications.rs` for criteria 2, 3 and 5 through the shell, and in `crates/vibe-editor/tests/play_game/progress.rs` for Cancel of Play. The look is checked by inspection of the snapshot `notifications_status_bar.png` and of screenshots of the editor during a Play of the demo.
