# REQ-INPUT-021: A game reads the gamepads that are connected

| Field | Value |
|---|---|
| ID | REQ-INPUT-021 |
| Area | Input |
| Priority | High |
| Status | Implemented |
| Source | Issue #1708; [ADR-0238](../../decisions/ADR-0238-gamepads-read-beside-the-window.md) |
| Crates | `vibe-core`, `vibe-input` |

## Requirement

A game with a window SHALL be able to read the buttons, the sticks and the triggers of every gamepad that is connected, in the same way as the keys: the same state for every system of a frame, only while the window has the focus, and recorded and played again with the rest of the input.

## Rationale

A key is down or up, so a car that is steered with a key gets the whole lock or none. A stick and a trigger give the degrees between. Before #1708 a gamepad that was plugged in gave a game nothing.

## Acceptance criteria

1. A gamepad is in `Gamepads` from its connection, or from the start of the game, until it is removed, with a number that stays the same. Being told again that it is connected changes nothing.
2. A button is pressed, just pressed or just released as a key is, also for a tap within one frame.
3. A stick gives two values from -1 to 1, to the right and up. A trigger gives one from 0 to 1. Neither is only a button.
4. For a game with one player, `in_hand` gives the gamepad that was used last. A stick that nobody touches does not count as used.
5. When the window loses the focus, every button is released and every stick and trigger reads 0. Without the focus nothing of a gamepad counts, but which ones are connected is still known. With the focus again, a stick that is still held counts again, and a button when it is pressed anew.
6. A recording gives every frame the same gamepad again. While it plays, the gamepads of the machine do not count, and after it none of the recording is left.
7. A program without a window opens no device of the machine.
8. When no gamepad was found in the first seconds, the log says so once, as information. It is not said after one was there.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_input_021_a_gamepad_is_there_from_its_connection_to_its_removal` in `crates/vibe-input/tests/gamepads.rs` |
| 2 | `req_input_021_a_button_is_just_pressed_and_just_released_for_one_frame` |
| 3 | `req_input_021_every_stick_and_trigger_of_the_engine_has_one_of_the_library` and `req_input_021_a_shoulder_is_a_button_and_a_trigger_is_not` in `crates/vibe-input/src/gamepad_source.rs` |
| 4 | `req_input_021_the_gamepad_that_was_used_last_is_the_one_in_hand` |
| 5 | `req_input_021_the_window_without_the_focus_lets_go_of_everything`, and `req_input_021_a_gamepad_counts_only_with_the_focus_but_is_known_without_it` in `crates/vibe-core/src/input_gate.rs` |
| 6 | `req_input_021_a_recording_gives_every_frame_the_same_gamepad_again` |
| 7 | `req_input_021_a_program_without_a_window_opens_no_device` in `crates/vibe-input/src/gamepad_source.rs` |
| 8 | `req_input_021_that_no_gamepad_was_found_is_said_once` in the same file |

## Notes

**As built (#1708).** `Gamepads` is a resource that `InputPlugin` adds. What a gamepad did comes into the world as `WindowReport::Gamepad`, through the gate and the recorder that the keys go through.

Not part of this requirement, and not built: a gamepad in named actions (REQ-INPUT-009) and in the menus of the engine (REQ-UI-003), rumble, a gamepad in a browser, on phones and tablets, and in a game that the editor plays in its Viewport.
