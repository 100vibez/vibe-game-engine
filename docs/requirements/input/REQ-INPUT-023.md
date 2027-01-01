# REQ-INPUT-023: A game can put right what a gamepad reports wrongly

| Field | Value |
|---|---|
| ID | REQ-INPUT-023 |
| Area | Input |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1708; [ADR-0238](../../decisions/ADR-0238-gamepads-read-beside-the-window.md) |
| Crates | `vibe-input` |

## Requirement

A game SHALL be able to say, as data, which button of a gamepad is which and which direction of a stick is turned round.

## Rationale

Which button is which comes from a table of the gamepads that are sold. A gamepad that is newer than the table, or wrong in it, has its buttons in other places, or up and down of a stick turned round. The player with that gamepad cannot wait for a new version of the engine.

## Acceptance criteria

1. A button with an entry counts as the button of the entry. Two buttons can be exchanged. When two buttons of the device count as the same one, it is down while either is.
2. A direction of a stick that is named as turned reads with the other sign. The other directions stay as they are. A trigger has one direction and is never turned.
3. Setting other corrections lets go of everything that is held, so that no button stays down under its old name.
4. The corrections can be read from a file and written to one. What is left out of the file is not corrected.
5. Without corrections everything is as the device reports it.

## Verification

Tests in `crates/vibe-input/tests/gamepads.rs`:

| Criterion | Test |
|---|---|
| 1, 2, 3 | `req_input_023_the_game_puts_buttons_and_sticks_right_that_are_reported_wrongly`, `req_input_023_a_button_is_down_while_one_of_those_that_count_as_it_is` |
| 4 | `req_input_023_a_layout_is_read_from_the_settings_of_a_player`, `req_input_023_a_layout_that_is_written_reads_back_the_same` |
| 5 | `req_input_023_without_corrections_every_stick_reads_as_the_device_gives_it` |

## Notes

**As built (#1708).** `Gamepads::set_layout(GamepadLayout { buttons, turned })`. The corrections hold for every gamepad of the machine. A recording keeps what the device reported, so other corrections apply to an old recording too.

A gamepad with a stick or a trigger that the library does not see at all is not put right by this. For such a one a player can give the library a line for its table in the environment variable `SDL_GAMECONTROLLERCONFIG`.
