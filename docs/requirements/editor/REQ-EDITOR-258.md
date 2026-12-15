# REQ-EDITOR-258: Play during a build in the background waits for that build

| Field | Value |
|---|---|
| ID | REQ-EDITOR-258 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #862; ADR-0076, decision 4.3; ADR-0114 |
| Crates | `vibe-editor` |

## Requirement

Play, and Update Game Components, pressed while the build in the background runs Cargo on the sources as they are SHALL go on with that Cargo, showing its progress as for a build of their own, instead of starting a second Cargo.

## Rationale

A second Cargo would wait for the lock of the first (`Blocking waiting for file lock`) and then find little left to do, or the first would have to be stopped and the work of the units that it was compiling lost. The user who presses Play during a build in the background wants that build.

## Acceptance criteria

1. Play during a build of Cargo in the background, with no change since it started, starts no Cargo: Play's task is at the stage "Compiling the game", with Cargo's count of units so far, and the build leaves the list of the status bar.
2. The lines that the build wrote before Play are read as if Play had started it: Cargo's status lines and errors are in the Console, and a build that fails ends Play with its first error (REQ-EDITOR-087).
3. When the build ends well, Play goes on as after a build of its own: the component types, then the game.
4. When the sources changed after the build started, or the build in the background is writing the component types, Play stops it and runs its own Cargo.

## Verification

| Criterion | Test |
|---|---|
| 1, 2, 3 | `req_editor_258_play_during_a_build_waits_for_it` in `crates/vibe-editor/tests/play_game/background.rs` |
| 4 | Inspection of `take_background_build` in `crates/vibe-editor/src/session/background_build/mod.rs` |

## Notes

The Cargo that Play takes over keeps its low priority: on Unix a process cannot raise its own priority again without privileges.
