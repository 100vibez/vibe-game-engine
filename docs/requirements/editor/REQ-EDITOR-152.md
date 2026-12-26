# REQ-EDITOR-152: Toasts at the bottom right say how work ended

| Field | Value |
|---|---|
| ID | REQ-EDITOR-152 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #669; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0070-tasks-in-the-status-bar-and-toasts.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL show a toast at the bottom right of its window, over the panes and above the status bar, for each piece of work whose end it reports: a card with the icon of its state, a title, one line that may end with a link, and a close button.

## Rationale

How Play or a build ended was a card over the Viewport, and other work said it only in the Console. A toast is where users of shipped editors look for how work ended (`docs/editor/design.md`, ADR-0070).

## Acceptance criteria

1. `EditorSession::post_toast` posts a toast of a level (success, information, warning, error), with a title and a line, and optionally a link and the first error of a failure.
2. A toast is a card 300 points wide in `bg.raised`, with a border of `line.strong`, corners of 8 and the shadow of the theme: the filled icon of its state in the state's colour, the title in Section style, a close button named "Close \<title>", and under the title the line in Small text, over at most two rows (REQ-EDITOR-193), cut with an ellipsis when it is longer and whole in its tooltip.
3. A link ("Show in Console", "Show in folder") stands at the right of the line when both fit, and under it otherwise. "Show in Console" brings the Console to the front, at the entry that the toast names; "Show in folder" opens the folder in the file manager of the system.
4. The toasts stack 8 points from the right edge of the window and 8 points above the status bar, the newest at the bottom, 8 points apart; at most four are shown.

## Verification

Tests named `req_editor_152_*` in `crates/vibe-editor/tests/notifications.rs`. The look is checked by inspection of the snapshot `notifications_toasts.png` and of screenshots of the editor.
