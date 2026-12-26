# REQ-EDITOR-087: A failed Play or Build says so with the first error, and the whole output is in the Console

| Field | Value |
|---|---|
| ID | REQ-EDITOR-087 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #659; `docs/decisions/ADR-0042-play-and-build-show-their-progress.md` |
| Crates | `vibe-editor` |

## Requirement

When Play, Build, Run Build or Update Game Components fails, the editor SHALL say so where the user looks, with the first error that the compiler, Cargo or the game wrote and where it is, and SHALL keep the whole output in the Console.

## Rationale

A build that fails wrote its errors among hundreds of lines in the Console (REQ-EDITOR-080). The first error is the one to fix; the others often follow from it.

## Acceptance criteria

1. The first error is the first line of the error output, among the lines that a terminal keeps, that starts with `error[` or `error:`, with the place of the `-->` line under it; or a line `thread '…' panicked at <place>:`, with the line under it as the message.
2. A task that fails ends with the reason and the first error, when there is one. Its toast (REQ-EDITOR-155) says "\<task> failed" with the icon of an error, the error in a box with its place under it, and the reason; it stays until it is closed, and the bell keeps it (REQ-EDITOR-154).
3. "Show in Console" on the toast brings the Console to the front, scrolled so that the entry of the first error is in view, and marks all its rows (REQ-EDITOR-089).
4. Every line of the output that a terminal keeps is in the Console, as before (REQ-EDITOR-080).

## Verification

Tests named `req_editor_087_*`: in `crates/vibe-editor/src/cargo_output.rs` for the lines of criterion 1, and in `crates/vibe-editor/tests/play_game/progress.rs` with a small program that fails as a build does and one that panics, for criteria 2 to 4 through the session and the shell. The look of the toast is checked by inspection of a screenshot of a Play of the demo with an error in its code.
