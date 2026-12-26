# REQ-EDITOR-153: Success fades after five seconds; warnings and errors stay and are in the Console

| Field | Value |
|---|---|
| ID | REQ-EDITOR-153 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #669; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0070-tasks-in-the-status-bar-and-toasts.md` |
| Crates | `vibe-editor` |

## Requirement

A toast of success or of information SHALL close by itself five seconds after it was posted, or after the pointer left it; a toast of a warning or an error SHALL stay until it is closed, and its title and line SHALL be a line of the Console.

## Rationale

What went well needs no answer; what went wrong must not disappear before it was read, and has to stay in the log (`docs/editor/design.md`, ADR-0070).

## Acceptance criteria

1. A toast of success or of information closes `TOAST_LIFE` (5 seconds) after it was posted, fading out over its last 300 ms. While the pointer is over it, its time starts again.
2. A toast of a warning or an error stays open until its close button is clicked.
3. Posting a warning or an error writes "\<title>: \<line>" to the Console at its level. The toast of a failed task writes nothing more: the task's own lines, with its first error and its reason, are there already (REQ-EDITOR-087).
4. A closed toast stays in the list of the bell (REQ-EDITOR-154).

## Verification

Tests named `req_editor_153_*` in `crates/vibe-editor/src/session/toasts.rs` and `crates/vibe-editor/tests/notifications.rs`; `req_editor_087_show_in_console_reveals_the_first_error` in `crates/vibe-editor/tests/play_game/progress.rs`. The fading is checked by inspection of the running editor.
