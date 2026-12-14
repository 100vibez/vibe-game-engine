# REQ-EDITOR-085: The progress of a build is the units that Cargo has done of those that it planned

| Field | Value |
|---|---|
| ID | REQ-EDITOR-085 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #659; `docs/decisions/ADR-0042-play-and-build-show-their-progress.md` |
| Crates | `vibe-editor` |

## Requirement

While Cargo builds the game for Play or Build, the progress bar SHALL show the units of the build that Cargo has done of the units that it planned, as Cargo's own progress line counts them, and SHALL not show a share that Cargo did not give.

## Rationale

A bar that moves by time or by a guess says nothing about the build. Cargo's scheduler knows the units of the build: each library, program and build script that it compiles, and each run of a build script. It writes them in its progress line, which it draws only on a terminal unless it is asked to draw it always. Other sources were weighed in ADR-0042: the unit graph needs a nightly toolchain, and an estimate from `cargo metadata` gave 432 units for a build of 392.

## Acceptance criteria

1. Every Cargo that Play and Build run has `CARGO_TERM_PROGRESS_WHEN=always` and `CARGO_TERM_PROGRESS_WIDTH` in its environment.
2. The output of a program is read in pieces ended by `\n`, `\r\n` or a `\r` alone; the text of a line whose end has not arrived is read too. A piece that ends with `\r` alone, or has not ended, is not shown in the Console.
3. A line `Building [==>   ] 125/392: vibe-core, wgpu(build)` on the error output sets the units to 125 done of 392, and what compiles now to `vibe-core` and `wgpu(build)`. The status bar shows `125 / 392`, the list of tasks also the share done, floored to a whole percent (`125 / 392  ·  31%`), and the bar is full to that share, never past the whole. The line is not shown in the Console.
4. Until Cargo has written a progress line in the stage, the bar moves without an end and the list of tasks says "Counting"; what compiles comes from Cargo's `Compiling` lines.
5. A stage that follows starts without units: the counts of one run are not shown for the next.
6. While Cargo says that it waits for the lock of another Cargo, the stage says that it waits for another build.

## Verification

Tests named `req_editor_085_*`: in `crates/vibe-editor/src/cargo_output.rs` for the lines of Cargo, in `crates/vibe-editor/src/game_process.rs` for the pieces of criterion 2, in `crates/vibe-editor/src/session/activity.rs` for criteria 3, 5 and 6, in `crates/vibe-editor/src/shell/task_paint.rs` for the texts, and in `crates/vibe-editor/tests/play_game/progress.rs` with a small program that writes Cargo's progress line in place for criteria 2 to 4 end to end, and the environment of criterion 1 for Play and Build.
