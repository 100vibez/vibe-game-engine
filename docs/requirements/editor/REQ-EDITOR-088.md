# REQ-EDITOR-088: A diagnostic of the compiler is one entry of the Console, with the level of its header

| Field | Value |
|---|---|
| ID | REQ-EDITOR-088 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #659, review of pull request #677 |
| Crates | `vibe-editor` |

## Requirement

The Console SHALL show each diagnostic that the compiler, Cargo or a panicking game writes, its header and the lines that belong to it, as one entry with the level of its header.

## Rationale

The compiler writes one error or warning as a header and several lines under it: the place, the code with its marks, notes and help. Shown line by line, only the header was an error or a warning and the rest were information, the counts of the levels were wrong, and the filters split a diagnostic apart. A diagnostic is one thing to read.

## Acceptance criteria

1. A line of the error output that starts with `error` or `warning` followed by `[` or `:`, or a line `thread '…' panicked at …`, starts a diagnostic. The lines after it belong to it while they are a place (`-->`, `:::`), a line of code or its marks (`|`, `12 |`), a note (`= note`, `= help`), a sub-diagnostic (`note:`, `help:`), or, after a panic, the message of the panic. A blank line, any other line, or the end of the program ends it; a diagnostic whose lines stop coming for a frame of the editor is complete too.
2. A diagnostic is one notice, its lines joined, with the level of its header: an error, a warning, or for a panic an error. It counts once in that level, and the filters show or hide it whole.
3. The Console shows the header in the colour of the level and the other lines under the text of the header, in the colour of text; the rows of the entry are as many as its lines.
4. Show in Console (REQ-EDITOR-087) scrolls to the entry whose header is the first error, and marks all its rows.
5. Other lines stay lines of their own, as before (REQ-EDITOR-080).

## Verification

Tests named `req_editor_088_*`: in `crates/vibe-editor/src/diagnostics.rs` for the lines of criterion 1, in `crates/vibe-editor/src/session/game_notices.rs` for the levels of criterion 2, and in `crates/vibe-editor/tests/play_game/progress.rs` with a small program that writes a warning and an error as the compiler does, for criteria 2 to 4 through the session and the shell. The rows and the mark of criteria 3 and 4 are checked by inspection of a screenshot of a failed Play of the demo.
