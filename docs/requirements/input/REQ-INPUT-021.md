# REQ-INPUT-021: A game reads the gamepads that are connected

| Field | Value |
|---|---|
| ID | REQ-INPUT-021 |
| Area | Input |
| Priority | High |
| Status | Implemented |
| Source | Issue #1708; [ADR-0238](../../decisions/ADR-0238-gamepads-read-beside-the-window.md) |
| Crates | `vibe-core`, `vibe-input`, `vibe-engine` |

## Requirement

A game with a window SHALL be able to read the buttons, the sticks and the triggers of every gamepad that is connected, in the same way as the keys: the same state for every system of a frame, only while the window has the focus, and recorded and played again with the rest of the input.

## Rationale

A key is down or up, so a car that is steered with a key gets the whole lock or none. A stick and a trigger give the degrees between. Before #1708 a gamepad that was plugged in gave a game nothing.

## Acceptance criteria

1. A gamepad is in `Gamepads` from its connection, or from the start of the game, until it is removed, with a number that stays the same. Being told again that it is connected changes nothing.
2. A button is pressed, just pressed or just released as a key is, also for a tap within one frame.
3. A stick gives two values from -1 to 1, to the right and up. A trigger gives one from 0 to 1. Neither is only a button.
4. For a game with one player, `in_hand` gives the gamepad that was used last: a button was pressed anew, or a stick or a trigger moved and stands outside its dead zone. What was held before, and being told again that a gamepad is connected or where its sticks and triggers stand, do not count as used. While none was used, the first one that is held outside its dead zone is taken, and else the first one.
5. When the window loses the focus, every button is released and every stick and trigger reads 0. Without the focus nothing of a gamepad counts, but which ones are connected is still known. With the focus again, a stick that is still held counts again, and a button when it is pressed anew. What was pressed without the focus does not count after it either, also when no frame passed between.
6. A recording gives every frame the same gamepad again. What was held before it starts is let go: a button counts when it is pressed anew, and a stick or a trigger that is still held counts again by the next step, in the game and in the recording alike. The same holds after a load, and for a recording that is started while another one plays. The end of a recording lets go of nothing. What is pressed while the game does not run yet, before its first picture, is in neither ([REQ-SCENE-045](../scene/REQ-SCENE-045.md)), and what was held when that began is let go of in the first step after it, in both. While a new scene waits for its first picture, the game gets nothing of a gamepad, as of the keys. From the moment the playing is asked for, the gamepads of the machine do not count, and after it none of the recording is left. This holds at every border between recording, playing, loading and the running game, also when a load fails: what came during the load and was not told yet comes before what follows it, and does not get into another recording.
7. A program without a window opens no device of the machine, unless it asks the reader itself.
8. When no gamepad was found in the first seconds, the log says so once, as information. It is not said after one was there, however short.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_input_021_a_gamepad_is_there_from_its_connection_to_its_removal` in `crates/vibe-input/tests/gamepads.rs`; `req_input_021_a_gamepad_that_was_there_before_the_game_is_there_in_its_first_frame` in `crates/vibe-input/src/gamepad_source/device/tests.rs`. That the library then names one was tried with a gamepad made by the kernel. `req_input_021_a_gamepad_that_is_unplugged_during_a_load_is_gone_after_it` and `req_input_021_a_recording_that_stops_during_a_load_keeps_no_gamepad_that_is_gone` in `crates/vibe-input/tests/gamepad_recording.rs` |
| 2 | `req_input_021_a_button_is_just_pressed_and_just_released_for_one_frame` |
| 3 | `req_input_021_what_a_gamepad_does_reaches_the_engine_with_its_value`, `req_input_021_a_gamepad_that_is_there_says_where_its_sticks_and_triggers_stand`, `req_input_021_every_stick_and_trigger_of_the_engine_has_one_of_the_library` and `req_input_021_a_shoulder_is_a_button_and_a_trigger_is_not` in `crates/vibe-input/src/gamepad_source/device/tests.rs` |
| 4 | `req_input_021_the_gamepad_that_was_used_last_is_the_one_in_hand`, `req_input_021_a_gamepad_that_is_held_is_taken_while_none_was_used`, `req_input_021_a_gamepad_is_not_used_by_what_was_held_before`, `req_input_021_a_gamepad_that_comes_back_is_not_in_hand_until_it_is_used`; `req_input_021_a_trigger_that_is_held_takes_no_other_gamepad_out_of_the_hand` in `crates/vibe-input/src/gamepad_source/device/tests.rs` |
| 5 | `req_input_021_the_window_without_the_focus_lets_go_of_everything`, `req_input_021_the_focus_said_again_releases_nothing`, `req_input_021_a_trigger_that_is_held_counts_again_with_the_focus`, `req_input_021_the_focus_that_is_lost_at_the_end_of_a_recording_lets_go`, and `req_input_021_a_gamepad_counts_only_with_the_focus_but_is_known_without_it` in `crates/vibe-core/src/input_gate.rs`; `req_input_021_a_press_counts_by_the_focus_it_was_made_with` in `crates/vibe-core/src/window_loop/gamepad_tests.rs` |
| 6, and 1, 4 and 5 at every border | `req_input_021_every_short_sequence_is_as_the_machine_and_as_its_replay` and `req_input_021_nothing_is_lost_or_left_at_the_borders_of_a_run` in `crates/vibe-input/src/gamepad_source/device/sequence_tests.rs`, and there, by hand, `req_input_021_every_longer_sequence_is_as_the_machine_and_as_its_replay`; in `crates/vibe-input/tests/gamepad_recording.rs`: `req_input_021_a_recording_gives_every_frame_the_same_gamepad_again`, `req_input_021_what_was_held_before_a_recording_is_in_neither_the_game_nor_the_recording`, `req_input_021_the_gamepad_in_hand_is_the_same_when_a_recording_plays`, `req_input_021_no_gamepad_of_the_machine_is_in_a_recording_that_plays`, `req_input_021_nothing_of_a_recording_is_left_and_the_first_press_after_it_counts`, `req_input_021_a_recording_that_follows_another_has_only_its_own_gamepads`, `req_input_021_what_was_done_before_the_first_picture_is_in_neither`, `req_input_021_a_recording_that_starts_while_another_plays_gives_the_same_again`, `req_input_021_a_gamepad_stays_known_at_a_start_and_in_a_wait`; in `crates/vibe-input/tests/gamepad_ends_of_runs.rs`: `req_input_021_a_gamepad_that_left_after_a_load_is_in_nothing_that_follows`, `req_input_021_what_is_done_after_a_load_counts_in_what_follows`, `req_input_021_a_focus_that_is_lost_after_a_load_lets_go`, `req_input_021_a_recording_that_failed_before_its_first_frame_forgets_no_gamepad`, `req_input_021_a_focus_that_is_lost_and_got_after_a_recording_leaves_nothing_held`, `req_input_021_a_press_while_the_steps_wait_is_in_neither_the_game_nor_the_recording`, `req_input_021_letting_go_for_a_wait_leaves_the_hand_and_every_button_up`, `req_input_021_what_came_for_a_recording_that_never_began_is_not_lost`, `req_input_021_what_came_for_a_playing_that_never_began_is_not_lost`, `req_input_021_what_the_machine_did_before_a_recording_plays_is_not_in_it`; `req_input_021_the_first_picture_lets_go_of_a_gamepad_in_the_recording_too` in `crates/vibe-engine/src/open_worlds/holding/gamepad_tests.rs`; `req_input_021_a_gamepad_that_is_taken_reads_as_let_go_until_the_next_frame` in `crates/vibe-input/tests/gamepads.rs`; `req_scene_045_the_first_picture_of_a_game_waits_too` and `req_scene_045_menus_answer_and_the_new_scene_gets_no_input` in `crates/vibe-engine/src/open_worlds/holding/tests.rs`; and `req_input_021_a_recording_starts_and_ends_with_the_gamepads_of_the_machine` and `req_input_021_a_trigger_that_is_held_counts_by_the_next_step_after_a_wait` in `crates/vibe-input/src/gamepad_source/device/tests.rs` |
| 7 | `req_input_021_a_program_that_no_window_asks_does_not_try_to_open_a_device` in the same file |
| 8 | `req_input_021_that_no_gamepad_was_found_is_said_once`, `req_input_021_the_log_says_once_that_no_gamepad_was_found_and_only_when_none_was` in the same file |

**By hand, since it needs a device.** Three operations of `Gilrs` in `crates/vibe-input/src/gamepad_source/device.rs` are in no test of the checks, so a fault in them would pass: that every event of the queue is handed on (`changes`), and that the library is asked for the value of each stick and of each trigger (`everything`). They are tried with the example `gamepads`. On Linux this was done with a gamepad made by the kernel for the test, not with a real one.

## Notes

**As built (#1708).** `Gamepads` is a resource that `InputPlugin` adds. What a gamepad did comes through the gate that the keys go through, as `WindowReport::Gamepad`. From there it has a way of its own (`crates/vibe-input/src/gamepad_line.rs`): it waits in one line, with the changes of the focus, until the next frame. There one system goes through the line once, in order, and makes the list of what counts in this step. The start and the end of a recording or of a playing, and a wait, are in that list as the changes that they mean, such as a button that goes up. The state of the game is made of the list, and a recording keeps the same list. Only at a load is there nothing to keep: the game and the one that plays its recording both let go there ([REQ-INPUT-020](REQ-INPUT-020.md)).

The generated test runs every sequence of up to three of 26 operations after twelve beginnings: what two gamepads and the focus do, and each border, with and without a frame between, in both versions of the file, also a recording that is made while another plays. It checks each frame against a model of the machine, and plays every recording that it made. One thing it does not do: ask for a load of a recording that is made while another recording plays. REQ-INPUT-020 does not say what happens then, for the keys as for a gamepad. Nothing refuses it: an ordinary recording plays on during the load, and what it does meanwhile is missing in the one that is made.

A stick or a trigger that is held when its gamepad is found reads 0 until it moves, because the library gives no value before. A gamepad that is not in the table of the library can have no triggers ([ADR-0238](../../decisions/ADR-0238-gamepads-read-beside-the-window.md)).

Not part of this requirement, and not built: a gamepad in named actions (REQ-INPUT-009) and in the menus of the engine (REQ-UI-003), rumble, a gamepad in a browser, on phones and tablets, and in a game that the editor plays in its Viewport.
