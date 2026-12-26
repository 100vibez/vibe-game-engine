# REQ-EDITOR-154: The bell lists the toasts of the session

| Field | Value |
|---|---|
| ID | REQ-EDITOR-154 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #669; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0070-tasks-in-the-status-bar-and-toasts.md` |
| Crates | `vibe-editor` |

## Requirement

The status bar SHALL end at the right with a bell that lists the toasts of the session, the newest first, and that marks a warning or an error that was not seen.

## Rationale

A toast that closed by itself, or was closed, may still be wanted; the bell keeps them for the session (`docs/editor/design.md`).

## Acceptance criteria

1. The bell is a button of 22 points, named "Notifications", or "Notifications (\<n>)" when the session has toasts.
2. A click opens a list above it: the header "Notifications" with Clear, then a row per toast, the newest first, with the icon of its state, its title, its line and when it was posted in words ("now", "4 min ago"). A click on a row with a link follows the link. With no toasts the list says "No notifications yet". More than five toasts scroll in 360 points.
3. While a toast of a warning or an error has not been seen, the bell has a dot in the colour of the most important of them. Opening the list, or closing the toast, marks it seen.
4. Clear forgets every toast of the session.

## Verification

Tests named `req_editor_154_*` in `crates/vibe-editor/src/session/toasts.rs`, `crates/vibe-editor/src/shell/notifications/mod.rs` and `crates/vibe-editor/tests/notifications.rs`. The look is checked by inspection of the snapshot `notifications_bell.png`.
