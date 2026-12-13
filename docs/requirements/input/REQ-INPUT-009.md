# REQ-INPUT-009: An action gives a value from its keys and buttons

| Field | Value |
|---|---|
| ID | REQ-INPUT-009 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Issue #564; item G5 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0024](../../decisions/ADR-0024-actions-with-a-value.md) |
| Crates | `vibe-input` |

## Requirement

An action SHALL give a value in one and in two dimensions from its keys and buttons, with a length of at most 1.

## Rationale

Before #564, `InputActions` (`crates/vibe-input/src/action.rs`) told only whether an action was pressed. A game that walks with W, A, S and D read four actions or four keys, computed the direction itself, and moved faster on a diagonal unless it shortened the sum. Unity (a 2D vector composite), Godot (`Input.get_vector`) and Unreal (an action of type 2D) give that value with the diagonal at length 1.

## Acceptance criteria

1. An action of two keys, a negative and a positive one, has the value -1 while only the negative key is down, 1 while only the positive one is, and 0 while both or neither are.
2. An action of four keys has the value (x, y), x to the right and y up: one key gives a length of 1, two keys at right angles give (±0.7071, ±0.7071), two opposite keys give 0 on their axis.
3. A key, a mouse button or touch gives the value (1, 0) while it is down.
4. The keys and buttons of one action together give a value with a length of at most 1: two bindings of the same direction, such as W and the up arrow, give 1.
5. The keys of an axis or of four directions do not make the action pressed, just pressed or just released. The buttons do, as before.
6. An action that was not added has the value (0, 0).
7. A system of the phase `Update` reads the value of the keys that the window reported for its frame, and a key that stays down keeps its value in the next frames.

## Verification

Unit tests in `crates/vibe-input/src/action_value.rs`, and a test in `crates/vibe-input/tests/mouse_look.rs` with an app without a window:

| Criterion | Test |
|---|---|
| 1 | `req_input_009_two_keys_give_an_axis_from_minus_one_to_one` |
| 2 | `req_input_009_four_keys_give_a_vector_with_a_diagonal_of_length_one` |
| 3 | `req_input_009_a_button_gives_one_while_it_is_down` |
| 4 | `req_input_009_the_keys_of_an_action_together_give_at_most_one` |
| 5 | `req_input_009_keys_of_a_value_do_not_make_the_action_pressed`; the tests of `pressed` in `crates/vibe-input/src/action.rs` still pass |
| 6 | `req_input_009_an_action_that_was_not_added_has_no_value` |
| 7 | `req_input_009_a_system_reads_the_value_of_the_keys_of_its_frame` |

## Notes

**As built (#564).** The bindings are `InputBinding::Axis { negative, positive }` and `InputBinding::Vector { up, down, left, right }`, made with `ActionBindings::with_axis` and `with_vector`. The value is `InputActions::vector`, and `InputActions::axis` is its x. Both take the name and the three input resources, as `pressed` does. The motion of the mouse adds to the value with no limit (REQ-INPUT-010).

Only keys make an axis or four directions. A mouse button as one of them is not offered; it was not needed for the demo game.
