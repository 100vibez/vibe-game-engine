# REQ-INPUT-015: A recording plays in place of the devices, each frame one fixed step long

| Field | Value |
|---|---|
| ID | REQ-INPUT-015 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Issue #565; item G15 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0031](../../decisions/ADR-0031-recorded-input.md) |
| Crates | `vibe-core`, `vibe-input` |

## Requirement

While a recording plays, the engine SHALL give the systems the input of the recording frame by frame in place of the input of the window, and SHALL make each frame one fixed step of the recording long.

## Rationale

A test or a game that plays a file has to get the run that was recorded, on every machine. The input has to arrive in the same frame, and so in the same fixed step, as when it was recorded, and the time of a frame cannot come from the clock of the machine. A key that the person at the machine presses, or the pointer that crosses the window, must not change it. One engine that was looked at plays a trace one recorded frame for each update, on devices of its own that are not the real ones.

## Acceptance criteria

1. The reports of frame n of the recording reach the systems in the n-th frame after `InputPlayer::play`, counted from 0, in the order of the recording, before the systems of the window write the state of keyboard, mouse and touch.
2. Each frame that plays is one step of the recording long: `FixedTime::step` is the step of the recording, `Time::delta` is that step, the phase `FixedStep` runs once, and the clock of the machine is not read.
3. While a recording plays, the reports of input of the window (REQ-INPUT-013, criterion 2) do not reach the world. A new size of the window does.
4. In the frame after the last frame of the recording, the input of the window reaches the world again; the keys and mouse buttons that the recording left down are released, and its touches that did not end are cancelled; the clock and the fixed step are as they were before `play`.
5. `InputPlayer::stop` ends the playing in the same way, from the next frame.

## Verification

Tests in `crates/vibe-input/tests/playback.rs` with an app without a window, and a unit test of the window loop in `crates/vibe-core/src/window_loop.rs`:

| Criterion | Test |
|---|---|
| 1 | `req_input_015_the_reports_of_a_frame_reach_the_systems_of_that_frame` |
| 2 | `req_input_015_a_frame_that_plays_is_one_step_of_the_recording` |
| 3 | `req_input_015_the_window_input_is_held_back_while_a_recording_plays` (the window loop); `req_input_015_the_input_comes_from_the_recording_while_it_plays` |
| 4 | `req_input_015_after_the_end_the_keys_are_released_and_the_clock_is_back` |
| 5 | `req_input_015_stop_ends_the_playing_in_the_next_frame` |

## Notes

[REQ-INPUT-020](REQ-INPUT-020.md) defines a separate mode for loads. During waits the app still updates, but playback and game time do not advance. Only the loading view receives live input. The ordinary mode is unchanged.

**As built (#565).** `InputPlayer` of `vibe-input`, with `play`, `play_file` and `stop`. Its system is the first of the phase `Input`, before the clock, so the reports it sends are where the window loop puts its own, between two frames. The window loop holds back the reports of input while the resource `InputSource` of `vibe-core` is `Recording`; the player sets it. This adds one thing to criterion 1 of [REQ-CORE-013](../core/REQ-CORE-013.md): the window loop reads `InputSource` before it hands a report over.
