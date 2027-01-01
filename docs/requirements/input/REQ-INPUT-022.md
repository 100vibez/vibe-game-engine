# REQ-INPUT-022: A stick and a trigger have a dead zone that the game sets

| Field | Value |
|---|---|
| ID | REQ-INPUT-022 |
| Area | Input |
| Priority | High |
| Status | Implemented |
| Source | Issue #1708; [ADR-0238](../../decisions/ADR-0238-gamepads-read-beside-the-window.md) |
| Crates | `vibe-input` |

## Requirement

A stick or a trigger that is moved less than its dead zone SHALL read 0, and beyond it the value SHALL grow from 0 to 1 without a step.

## Rationale

A stick that nobody touches does not stand exactly in its middle, and it differs from one gamepad to the next. Without a dead zone a car pulls to one side. With one that only cuts, the wheel would jump at its end.

## Acceptance criteria

1. Within the dead zone a stick reads (0, 0). The zone is round: it counts how far the stick is moved, not each direction for itself.
2. From the end of the dead zone the value grows in a straight line from 0 to 1 at the end of the way. A stick is never longer than 1, also in a corner.
3. The same holds for a trigger, with a dead zone of its own.
4. The default is 0.15 for a stick and 0.05 for a trigger. A game can set both at any time, for the gamepads that are connected and for later ones.
5. The value without a dead zone can be read too, and is what a recording keeps.
6. A value that is not a finite number changes nothing, connects no gamepad, is not recorded and does not reach the view of a load. That holds at every door: the device, the gate of the window, an event that a program sends, and `Gamepads::process`. A file of a recording that has one is refused: with the frame, the kind of the report and the gamepad for a number that the reader of JSON takes and `f32` cannot hold, such as `1e39`; with its line and column for one that the reader itself cannot hold, such as `1e309`. Every finite value is kept to the bit when a file is written and read again. A dead zone is held between 0 and 1, and one that is no number is the default.

## Verification

Tests in `crates/vibe-input/tests/gamepads.rs`:

| Criterion | Test |
|---|---|
| 1, 2 | `req_input_022_a_stick_grows_from_the_end_of_its_dead_zone_to_one` |
| 3 | `req_input_022_a_trigger_grows_from_the_end_of_its_dead_zone_to_one` |
| 4, 5 | `req_input_022_the_game_sets_the_dead_zone_also_for_what_is_connected`; for the recording `req_input_021_a_recording_gives_every_frame_the_same_gamepad_again` in `crates/vibe-input/tests/gamepad_recording.rs` |
| 6 | The doors, each with a value that is one beside those that are none: `req_input_022_no_door_to_the_game_lets_in_a_value_that_is_no_number` (the gate, an event, `Gamepads::process`), `req_input_022_the_view_of_a_load_gets_no_value_that_is_no_number`, `req_input_022_a_file_with_a_value_past_the_largest_number_is_refused` and `req_input_022_a_file_keeps_every_finite_value_to_the_bit` in `crates/vibe-input/tests/gamepad_values.rs`; `req_input_022_a_device_says_nothing_with_a_value_that_is_no_number` in `crates/vibe-input/src/gamepad_source/device/tests.rs`. `req_input_022_a_value_that_is_no_number_changes_nothing`, `req_input_022_a_value_that_is_no_number_makes_no_gamepad_known`, `req_input_022_a_dead_zone_that_is_none_does_not_move_a_gamepad`; `req_input_022_a_value_that_is_no_number_is_not_recorded` in `crates/vibe-input/tests/gamepad_recording.rs` |

## Notes

**As built (#1708).** `Gamepads::set_dead_zone(DeadZone { stick, trigger })`, `Gamepad::stick`, `left_trigger`, `right_trigger` and `raw`. A curve beyond the straight line, such as a softer middle for a steering wheel, is the game's.

The two defaults are a choice, not measured on gamepads.
