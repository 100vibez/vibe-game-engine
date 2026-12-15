# REQ-EDITOR-080: The output and the end of the game are shown in the Console, and a failure does not end the editor

| Field | Value |
|---|---|
| ID | REQ-EDITOR-080 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #608; `docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL show in the Console each line that the program of the game writes, and how the program ended, and a program that fails to build, cannot start or crashes SHALL be reported there without ending the editor.

## Rationale

The program of the game runs in a process of its own (REQ-EDITOR-078). Its errors, the errors of its build and the log of the engine are written to its outputs; without them in the Console a game that does not start would show nothing.

## Acceptance criteria

1. Each line of the standard output and of the error output of the program is a message of the Console, after `game: `, in the order in which it arrived from its stream, while the program runs. A line is what a terminal keeps: text that ends with a carriage return alone, which a terminal writes over, as Cargo's progress line, is read and not shown (REQ-EDITOR-085), and so is the line with which a game says that it shows a picture (REQ-EDITOR-086).
2. A line that starts with `error` or has `ERROR` is an error; one that starts with `warning` or has `WARN` is a warning; any other line is information.
3. A program that ends with an exit status that is not success while playing is an error that names the status; a program that ends well is "The game ended".
4. A build of Cargo that fails, and a program that ends with a failure while writing the types, is an error, and the game is not started; play mode ends.
5. A program that cannot be started is an error that names it; Play does not enter play mode.
6. After each of these the editor runs on: the scene can be changed and played again.
7. The output is read without blocking the interface: the editor's frame never waits for the program.

## Verification

Tests named `req_editor_080_*`: in `crates/vibe-editor/tests/play_game/` with small programs that crash, fail as a build does and do not exist, in `crates/vibe-editor/tests/play_game/cargo.rs` on Unix with a script that fails as Cargo does, and in `crates/vibe-editor/src/session/game.rs` for the levels of criterion 2. Criterion 7 is by inspection: the outputs are read on threads of their own and handed over through a channel, and the end of the program is asked with `try_wait` (`crates/vibe-editor/src/game_process.rs`).

## Notes

The levels are told by words that Cargo and the log of the engine write; another program's errors may show as information.
