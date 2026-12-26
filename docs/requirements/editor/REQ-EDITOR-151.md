# REQ-EDITOR-151: Several tasks show the first and their number, and a click lists them all

| Field | Value |
|---|---|
| ID | REQ-EDITOR-151 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #669; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0070-tasks-in-the-status-bar-and-toasts.md` |
| Crates | `vibe-editor` |

## Requirement

When more than one task runs, the status bar SHALL show the first and the number of tasks, and a click on either SHALL list every task with its name, stage, units and share, a bar, what it works on, the time and Cancel.

## Rationale

Two kinds of work can run at once (the game is compiled while the pictures of the assets are made); the status bar has room for one (ADR-0070).

## Acceptance criteria

1. With two tasks or more, a pill "\<n> tasks" stands at the right of the first task's Cancel.
2. A click on the first task or on the pill opens a list above the status bar: the header "Tasks" with "\<n> running", then a row per task with a spinner, its name, the time, Cancel when it can be cancelled, its stage, its units and share (`112 / 240  ·  46%`, or "Counting"; for an import the files and the share of its bytes, `0 / 4  ·  87%`, REQ-EDITOR-284), a bar over the width of the row, and what it works on (what Cargo compiles) when it is known.
3. The Build button of the top bar opens the same list while the build runs (REQ-EDITOR-103).
4. The list closes on a click outside it.

## Verification

Tests named `req_editor_151_*` in `crates/vibe-editor/tests/notifications.rs` and `crates/vibe-editor/src/session/tasks.rs`; `req_editor_103_build_shows_its_progress_and_opens_the_list_of_tasks` in `crates/vibe-editor/tests/top_bar.rs`. The look is checked by inspection of the snapshot `notifications_task_list.png`.
