# REQ-INPUT-014: A recording of input is a file that is read back as the same recording

| Field | Value |
|---|---|
| ID | REQ-INPUT-014 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Issue #565; item G15 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0031](../../decisions/ADR-0031-recorded-input.md) |
| Crates | `vibe-core`, `vibe-input` |

## Requirement

A recording of input SHALL be written to a file and read from it again as the same recording, and a file that is not a recording SHALL be refused with the reason.

## Rationale

A playthrough test plays a file that a person recorded once and that is kept in the repository (`devlog/roadmap/demo-game.md`). The file has to give back every number exactly: a motion of the mouse that is one bit off turns the camera a little differently, and the run that follows is no longer the one that was recorded.

## Acceptance criteria

1. A recording that is written and read again is the same: the same step, the same number of frames, and the same reports in the same frames, every number with the same bits. The same recording gives the same text.
2. The file is JSON (ADR-0017, rule 1): the step in nanoseconds, the number of frames, and each frame with input on a line of its own, with its number. A report is named in snake case; keys and mouse buttons are named as in a file of bindings (REQ-INPUT-012).
3. A missing file gives `RecordingError::Missing`, and a file that cannot be read `RecordingError::Io`.
4. A text that is not a recording gives `RecordingError::Invalid` with the reason: broken JSON, with its line and column; an unknown field or report; a field missing; a step of zero; frame numbers that do not grow, or that are not below the number of frames.

## Verification

Unit tests in `crates/vibe-input/src/recording.rs`, and tests in `crates/vibe-input/tests/recording_file.rs` that write and read files:

| Criterion | Test |
|---|---|
| 1 | `req_input_014_a_recording_written_and_read_again_is_the_same`; `req_input_014_every_number_keeps_its_bits`, with 100 000 numbers |
| 2 | `req_input_014_the_file_names_each_report_and_puts_a_frame_on_a_line`, which compares the whole text |
| 3 | `req_input_014_a_missing_file_is_missing` |
| 4 | `req_input_014_a_text_that_is_not_a_recording_is_refused`, with ten texts; `req_input_014_an_unknown_field_is_refused_wherever_it_stands`, in every object of a file with every kind of report |

## Notes

[REQ-INPUT-020](REQ-INPUT-020.md) defines a separate mode for loads. The file also records the mode and ordered waits with their step, destination and occurrence. Ordinary playback rejects this file. The ordinary mode is unchanged.
