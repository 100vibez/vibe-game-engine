# REQ-EDITOR-079: Stop ends the program of the game, and a game that ends ends play mode

| Field | Value |
|---|---|
| ID | REQ-EDITOR-079 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #608; ADR-0028; `docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md` |
| Crates | `vibe-editor` |

## Requirement

Stop SHALL end the program of the game that Play started, and a program of the game that ends by itself SHALL end play mode, so that the editor is back to editing whenever no game runs.

## Rationale

Play starts the program of the game (REQ-EDITOR-078). A program that kept running after Stop would be a second game the next time, and a play mode that went on after the game had ended would keep the scene locked for nothing.

## Acceptance criteria

1. Stop ends the program, whether it is writing the types or playing, and the process no longer exists afterwards. On Unix the programs that it started, such as Cargo's compilers, end with it. The Console says "Stopped the game".
2. After Stop the editor is editing, and the scene is as it was before Play, as REQ-EDITOR-045 asks.
3. A program that ends by itself while playing, well or not, ends play mode in the next frame of the editor.
4. While the program runs, Pause is disabled in the toolbar and refused by the session with a warning: another program cannot be paused. Stop is enabled, also outside play mode while the types are written (REQ-EDITOR-081).
5. The Play and Stop buttons of the Viewport's toolbar start and end the program.
6. A program that runs when the editor closes is ended.

## Verification

Tests in `crates/vibe-editor/tests/play_game/`, named `req_editor_079_*`, with a small program. That the process no longer exists is checked on Unix with `kill -0`. Criterion 6 is by inspection: the process is ended when its handle is dropped (`GameProcess`, `crates/vibe-editor/src/game_process.rs`).

## Notes

On Unix the program runs in a process group of its own, which Stop ends with `TERM` and then `KILL`, through the program `kill`; on Windows Cargo ends its children with it, by a job object (ADR-0033). A program that leaves the group keeps running. Pause without a program of the game is unchanged (REQ-EDITOR-029).
