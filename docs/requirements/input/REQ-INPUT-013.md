# REQ-INPUT-013: The input of a run is recorded frame by frame, each frame one fixed step long

| Field | Value |
|---|---|
| ID | REQ-INPUT-013 |
| Area | Input |
| Priority | High |
| Status | Implemented |
| Source | Issue #565; item G15 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0031](../../decisions/ADR-0031-recorded-input.md) |
| Crates | `vibe-core`, `vibe-input` |

## Requirement

While a game records its input, the engine SHALL keep each report of input that the window gave, with the number of the frame whose systems saw it, and SHALL make each recorded frame one fixed step long.

## Rationale

The playthrough tests of the demo play a level from recorded input (`devlog/roadmap/demo-game.md`, "How it is checked"). Before #565 nothing recorded input. A record of the time at which each key went down does not give the same run again: the frames of the next run fall at other times, and a key lands in another step of physics. A record by frame does, when every frame has the same length. Games have kept one record of input for each step of a fixed length since the 1990s, and two engines that were looked at have a setting that gives every frame the same length whatever the clock of the machine says.

## Acceptance criteria

1. A recording starts with the first frame after `InputRecorder::start` and ends at `InputRecorder::stop`. `stop` gives every frame since the start, numbered from 0, the frames without input included, and the length of the fixed step.
2. A frame keeps each report of input that the systems of the frame see, in the order of the window: keys, mouse buttons, moves of the pointer, the pointer entering and leaving the window, the motion of the mouse itself, the wheel, touches and the focus. A new size of the window is not input and is not kept.
3. Each recorded frame is one fixed step long, whatever the clock of the machine says: `Time::delta` of the frame is `FixedTime::step`, and the phase `FixedStep` runs once in it.
4. From the frame after `stop`, the clock gives the frames the lengths it gave before the start: those of the machine, or the length that a test had set.
5. `start` during a recording starts a new one. `stop` without a recording gives a recording of no frames.
6. Without a window, a recorded frame does not wait: 600 frames, ten seconds of steps, are recorded in less than two seconds.
7. With a window, a recorded frame that took less than one step by the clock of the machine waits for the rest, so that a game recorded on a display faster than the step runs at its real speed.

## Verification

Tests in `crates/vibe-input/tests/recording.rs` with an app without a window, and a manual check:

| Criterion | Verification |
|---|---|
| 1, 2 | `req_input_013_each_report_of_input_is_kept_with_its_frame` |
| 3, 4 | `req_input_013_a_recorded_frame_is_one_step_and_the_clock_comes_back` |
| 5 | `req_input_013_start_again_starts_anew_and_stop_alone_gives_no_frames` |
| 6 | `req_input_013_without_a_window_a_recorded_frame_does_not_wait` |
| 7 | **Open:** a person records a game with a window on a display of 120 Hz and sees it run at its real speed |

Criterion 7 needs a person and a real window, so the status is `Implemented` and not `Verified`.

## Notes

[REQ-INPUT-020](REQ-INPUT-020.md) defines a separate mode for loads. Count only game steps as recording frames. Loading updates consume no step, and the boundary clears held input. The ordinary mode is unchanged.

**As built (#565).** `InputRecorder` of `vibe-input`, with `start`, `stop` and `is_recording`; `stop` gives an `InputRecording`. `InputPlugin` adds it, and its system runs at the start of the phase `Input`, before the clock, which it gives frames of the step with `Clock::set_frame`. `Clock::frame` and `Clock::use_machine` of `vibe-core` let it put the clock back. Which reports are input is `WindowReport::is_input`.
