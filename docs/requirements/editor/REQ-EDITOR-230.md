# REQ-EDITOR-230: Play writes the component types only when the program of the game changed since it wrote them

| Field | Value |
|---|---|
| ID | REQ-EDITOR-230 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #809; `docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md`, amendment of 2026-12-15 |
| Crates | `vibe-editor` |

## Requirement

Play SHALL skip the run of the program of the game that writes the component types when the program that it would run is the program that last wrote them and neither that program nor `Components.vtypes` changed since, and SHALL run it otherwise.

## Rationale

Play ran the program twice: once to write the component types, and once on the scene (REQ-EDITOR-078, REQ-EDITOR-081). The types change only when the program does, but each Play paid for the first run: 0.67 to 1.33 seconds through `cargo run` on the M5 with nothing to build (issue #809).

## Acceptance criteria

1. After a run that wrote the types, for Play or for Update Game Components, the editor keeps in the project's `.vibe/ComponentTypesProgram.json` the path of the program, its size and the time of its last change, and the size and the time of the last change of `Components.vtypes`.
2. Play does not run the program to write the types when the record names the program that Play would run, with the same size and time, and `Components.vtypes` has the size and time of the record. The Console says "The component types are up to date", and Play goes on with the stage "Starting the game".
3. Play runs the program to write the types when there is no record, when the record cannot be read, when the program is another one or has another size or time, as after a new build, and when `Components.vtypes` was changed or removed.
4. A run that fails, or that ends well without writing the file, leaves no record of that program: the next Play runs it again.
5. Update Game Components (Add Component in the Inspector) runs the program also when the types are up to date.

## Verification

Tests named `req_editor_230_*`: in `crates/vibe-editor/src/session/types_record.rs` for the record and each change of criteria 1 and 3, with files of a temporary folder; in `crates/vibe-editor/tests/play_game/types_record.rs` with a small program for criteria 2 to 5 through Play: the same program twice, a file of types that changed, the program at another path, a program that writes no types, and Update Game Components.

## Notes

The time and size of a file are what a new build changes; a program that is changed by hand to the same size and time is not seen. A game whose types depend on more than its program, such as a file that it reads, writes them again through Update Game Components.
