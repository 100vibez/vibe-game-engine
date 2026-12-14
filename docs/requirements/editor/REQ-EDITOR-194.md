# REQ-EDITOR-194: A toast slides in from the right over 150 ms

| Field | Value |
|---|---|
| ID | REQ-EDITOR-194 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #753; `docs/decisions/ADR-0073-import-save-and-open-as-tasks.md` |
| Crates | `vibe-editor` |

## Requirement

A new toast SHALL slide in from the right edge of the window to its place over 150 ms, and the toasts above it SHALL move up to make room over the same time.

## Rationale

A toast appeared at its place in one frame, and the toasts above it jumped. A short move from the edge draws the eye to the new toast without hiding what is under it for long.

## Acceptance criteria

1. In the first frame in which a toast is drawn, its left edge is at the right edge of the window or beyond it.
2. It reaches its place 150 ms later, moving fast at first and slowly at the end (a cubic ease-out), and does not move after that.
3. The toasts above a new one move up to their new place over 150 ms.

## Verification

`req_editor_194_a_toast_slides_in_over_150_ms` in `crates/vibe-editor/src/shell/notifications/toasts.rs` for the curve; `req_editor_194_a_new_toast_starts_at_the_edge_and_reaches_its_place` in `crates/vibe-editor/tests/notifications.rs` for criteria 1 and 2 through the shell. The move is checked by inspection of the running editor.
