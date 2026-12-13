# REQ-INPUT-017: The same recording of input gives the same run

| Field | Value |
|---|---|
| ID | REQ-INPUT-017 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Issue #565; item G15 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0031](../../decisions/ADR-0031-recorded-input.md) |
| Crates | `vibe-input`, `vibe-engine` |

## Requirement

A run that is played from a recording SHALL end in the same state as the run that was recorded, and as every other run played from the same recording.

## Rationale

This is what a playthrough test needs from REQ-INPUT-013 to REQ-INPUT-016 together. A recording that gives a slightly different run is worse than none: the test fails for no change of the game, or passes for a level that a player cannot finish.

## Acceptance criteria

1. A game whose systems move a thing from its actions in the phase `Update` (keys of a vector, the motion of the mouse) and push a body of physics in the phase `FixedStep` (a key) records 300 frames from its start, with the clock of the machine. A new app of the same game that plays the recording ends with the same position, rotation and speed, to the bit, of the thing and of the body.
2. Two apps that play the same recording end in the same state, to the bit, also when one of them had its clock set to frames of another length before.
3. A recording that went through a file gives the same run as the recording itself.

## Verification

Tests in `crates/vibe-engine/tests/recorded_input.rs`, with games put together by `Game::into_app` without a window, and the physics of the engine:

| Criterion | Test |
|---|---|
| 1 | `req_input_017_a_played_run_ends_as_the_recorded_run` |
| 2 | `req_input_017_two_plays_of_one_recording_end_the_same` |
| 3 | `req_input_017_a_recording_from_a_file_gives_the_same_run` |

## Notes

The same state on every machine needs, besides this, that the systems of the game and the physics give the same numbers on every machine for the same input and the same steps. Rapier does this between machines of the same kind of processor; between kinds (x86 and ARM) only with its feature `enhanced-determinism`, which the engine does not turn on. See [ADR-0031](../../decisions/ADR-0031-recorded-input.md), "Not decided here".
