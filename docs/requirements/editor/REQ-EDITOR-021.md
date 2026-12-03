# REQ-EDITOR-021: The Console lists the editor's messages and keeps the most recent 1000

| Field | Value |
|---|---|
| ID | REQ-EDITOR-021 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #71; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Console pane SHALL list the messages of the editor's operations, oldest first and each with its level, SHALL keep only the 1000 most recent, and SHALL follow the newest line while the list is scrolled to its end.

## Rationale

The Console is where the editor reports what an operation did or why it failed: scenes created, opened and saved, and the errors of those actions. Its memory must stay bounded, because an editor runs for hours.

The old Console (`panels/console.rs`) has two defects that are not ported. The list it draws is recomputed only when the panel handles an input event, so a new message can stay invisible until the pointer reaches the panel. Its auto-scroll is never turned off by the user, so every new message jumps the view to the end while the user reads older lines.

## Acceptance criteria

1. Each message of an operation appears as one line `[LEVEL] message`, where LEVEL is `INFO`, `WARN` or `ERROR`, in the order the messages were produced.
2. Messages produced while the Console is hidden behind another tab are listed when it is shown.
3. Warning lines are drawn in the theme's warning colour and error lines in its error colour.
4. When more than 1000 messages have been received, only the 1000 most recent are kept; the oldest are dropped first.
5. While the list is scrolled to its end, a new line scrolls into view. After the user scrolls up, a new line does not move the view; once the user scrolls back to the end, the list follows the newest line again.
6. With no line kept, the pane says "No messages".
7. The picture of the pane matches a stored snapshot.

## Verification

Tests in `crates/vibe-editor/tests/console.rs`, named `req_editor_021_*`: tests of the console's store with no interface for criterion 4, and tests with `egui_kittest` for the others. The snapshot is `tests/snapshots/console_pane.png`. Criterion 2 is also checked by `req_editor_002_tabs_switch_and_reset_layout_restores_them` in `tests/shell.rs`.

## Notes

The messages are the notices of the editor session (levels Info, Warn and Error). Records written with the `log` crate go to the terminal and do not reach the Console, as in the old interface. The old Console also had a Debug level, whose only source was one fixed line written at start-up; the new editor produces no debug messages, so the level is not offered.

A line is drawn on one row. A message longer than the pane is cut with an ellipsis, and hovering it shows the whole text; this is provided by egui and has no test of its own here.

The old Console showed the time of each message in UTC, not in the user's time zone. The new Console shows no time: the standard library cannot give the local time, and adding a dependency for it is a separate decision.
