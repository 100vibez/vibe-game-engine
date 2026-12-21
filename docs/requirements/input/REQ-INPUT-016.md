# REQ-INPUT-016: A game can tell that a recording of input has ended

| Field | Value |
|---|---|
| ID | REQ-INPUT-016 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Issue #565; item G15 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0031](../../decisions/ADR-0031-recorded-input.md) |
| Crates | `vibe-input` |

## Requirement

A game and a test SHALL be able to tell whether the recording that plays has ended, and how far it has played.

## Rationale

A playthrough test runs frames until the recording has ended, and then checks the state of the level: that the exit was reached, or that a puzzle is solved (`devlog/roadmap/demo-game.md`, "How it is checked").

## Acceptance criteria

1. `InputPlayer::has_ended` is false until the frame that plays the last frame of the recording. From that frame on it is true, also for the systems of that frame, until the next `play` or `stop`.
2. `InputPlayer::frames_played` gives the number of frames of the recording that were played, and `InputPlayer::frame_count` the number of frames that it has.
3. A recording of no frames has ended in the first frame after `play`.
4. `InputPlayer::is_playing` is true from `play` until the recording has ended or `stop` is called.

## Verification

Tests in `crates/vibe-input/tests/playback.rs` with an app without a window:

| Criterion | Test |
|---|---|
| 1, 2, 4 | `req_input_016_a_system_sees_that_the_recording_has_ended_in_its_last_frame` |
| 3 | `req_input_016_a_recording_of_no_frames_ends_at_once` |

## Notes

[REQ-INPUT-020](REQ-INPUT-020.md) defines a separate mode for loads. Progress counts game steps, excluding waiting frames. An interrupted wait follows the failure and restoration rules of REQ-INPUT-020 criterion 7. The ordinary mode is unchanged.
