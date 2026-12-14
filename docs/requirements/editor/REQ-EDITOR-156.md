# REQ-EDITOR-156: The status bar shows the last message of the Console at its left

| Field | Value |
|---|---|
| ID | REQ-EDITOR-156 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #669; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0070-tasks-in-the-status-bar-and-toasts.md` |
| Crates | `vibe-editor` |

## Requirement

The status bar SHALL show at its left the last line of the Console with the icon of its level, and a click on it SHALL bring the Console to the front.

## Rationale

The Console is often behind the Assets tab, and a message said there goes unseen (`docs/editor/design.md`, "Layout").

## Acceptance criteria

1. The status bar is 26 points high in `bg.base`, its text Small; at its left the first line of the last entry of the Console, runs of spaces made one, in `text.secondary`, after the filled icon of its level (information in `text.secondary`, a warning in `state.warning`, an error in `state.error`), cut with an ellipsis before the right side.
2. Its accessible name is "Last message" and its value the text; the tooltip gives the whole entry.
3. A click brings the Console to the front.
4. The right side is, from the left: the tasks (REQ-EDITOR-150), the selection and the number of entities, the camera (REQ-EDITOR-047), and the bell (REQ-EDITOR-154), with a short line of `line.subtle` between the groups.

## Verification

`req_editor_156_the_last_message_is_at_the_left_and_shows_the_console` in `crates/vibe-editor/tests/notifications.rs`. The look is checked by inspection of the snapshots of the whole window, for example `default_layout.png`.
