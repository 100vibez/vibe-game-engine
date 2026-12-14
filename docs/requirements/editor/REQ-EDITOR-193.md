# REQ-EDITOR-193: The line of a toast takes two rows before it is cut

| Field | Value |
|---|---|
| ID | REQ-EDITOR-193 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #753; `docs/decisions/ADR-0073-import-save-and-open-as-tasks.md` |
| Crates | `vibe-editor` |

## Requirement

The line of a toast SHALL wrap onto a second row when it is wider than the toast, and SHALL be cut with an ellipsis only after that row.

## Rationale

The line was cut after one row (REQ-EDITOR-152). The reason of a failure, such as "Courtyard.vscene: The disk is read-only" after the name of a long file, was lost behind the ellipsis, and only the tooltip had it.

## Acceptance criteria

1. A line that fits in one row takes one row.
2. A longer line wraps between words onto a second row, and a line longer than two rows ends the second row with "…". The tooltip gives the whole line.
3. A link that does not fit at the right of the line stands under it (REQ-EDITOR-152).

## Verification

`req_editor_193_a_long_line_takes_two_rows` in `crates/vibe-editor/tests/notifications.rs` measures the height of the line of a toast with a short and with a long line. The look is checked by inspection of the snapshot `notifications_toasts.png` and of screenshots of the editor.
