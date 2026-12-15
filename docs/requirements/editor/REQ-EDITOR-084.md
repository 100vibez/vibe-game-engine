# REQ-EDITOR-084: Play and Build show what they are doing, for how long, with Cancel, until the game runs or the work is done

| Field | Value |
|---|---|
| ID | REQ-EDITOR-084 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #659; `docs/decisions/ADR-0042-play-and-build-show-their-progress.md` |
| Crates | `vibe-editor` |

## Requirement

From the moment Play, Build, Run Build or Update Game Components is started until the game shows its window, the work is done, it fails or it is cancelled, the editor SHALL show, without blocking the editor, what the task does now, how far it is, the time since it started, and a button that cancels it.

## Rationale

Play and Build run Cargo, which takes minutes for a build from nothing (ADR-0033, ADR-0034). The editor showed nothing of it but lines in the Console, which is often behind the Assets tab: the maintainer pressed Play and thought that nothing happened (issue #659).

## Acceptance criteria

1. The session tells the task that runs (`EditorSession::task_progress`): which task, its stage, the time since it started, Cargo's units (REQ-EDITOR-085) and what compiles now. The stages are: preparing the build folder, compiling the game, writing the component types, starting the game, copying the program, writing the packs, writing the project file. Each step of Play and Build enters its stage when it starts.
2. In the frame after the task starts, the status bar shows a spinner, the stage, the units, the progress bar, the time as a clock (`0:42`) and Cancel (REQ-EDITOR-150). It does not block the editor: the panes, the menus and the toolbar take input while it is shown.
3. A click on the task in the status bar lists it with what Cargo compiles (REQ-EDITOR-151).
4. Cancel ends the program of the task and the programs that it started, as Stop does (REQ-EDITOR-079): play mode ends, and a build leaves no `Build/` and no `.vibe/Building/` (REQ-EDITOR-082). A toast then says that the task was cancelled.
5. How the task ended is a toast (REQ-EDITOR-155): when it ended well or was cancelled, the toast closes by itself; when it failed, it stays until it is closed (REQ-EDITOR-153).
6. A new task forgets the end of the one before.

## Verification

Tests named `req_editor_084_*`: in `crates/vibe-editor/tests/play_game/progress.rs`, with a small program that acts as Cargo and a game, for criteria 1, 3, 4 and 6 in the session and in the shell; in `crates/vibe-editor/src/session/activity.rs` and `crates/vibe-editor/src/shell/task_paint.rs` for the counts and the clock. The look of the status bar (criterion 2) and the fading of the toasts (criterion 5) are checked by inspection of screenshots of the editor during a Play of the demo. The card of criterion 2 was replaced by the status bar in issue #669 (ADR-0070).
