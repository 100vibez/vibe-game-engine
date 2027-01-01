# REQ-UI-009: A menu tells the game when its focus moves, and a game gives its own keys to the menus

| Field | Value |
|---|---|
| ID | REQ-UI-009 |
| Area | UI |
| Priority | Medium |
| Status | Verified |
| Source | Issue #947, found by #928; [ADR-0132](../../decisions/ADR-0132-menu-events-and-a-games-keys-for-menus.md) |
| Crates | `vibe-engine` |

## Requirement

The engine SHALL send an event when the player moves the focus of a menu, with the button before, the button after and what moved it, SHALL tell with each pressed button what pressed it, and SHALL give a game a public group of systems in which its own input for the menus reaches the menu in front in the same frame.

## Rationale

A game plays a sound when the focus moves and maps keys of its own, such as W and S, to the menus. Before this, a game watched `MenuState` in every frame to notice a move, and a system of the game that moved the focus could not run before the menus in the phase `Input`: the system that does the requests for scenes, `do_scene_and_world_requests`, runs there with no group, and the order check (REQ-CORE-011) failed for a game's system between it and the menus. The two 2D examples worked around both (issue #947).

## Acceptance criteria

1. When the focus of the menu in front is on another button at the end of a frame than at its start, the engine sends one `MenuFocusMoved` in that frame, with the entity of the menu, the item before, the item after and what moved it: the keyboard, the mouse or a command of the game. A system of the phase `Update` reads it in the same frame.
2. No event is sent when the focus stays where it was: a key that is held, the cursor that moves within the button that has the focus or over a label, a move and a move back in one frame. None is sent when the menu starts to take the input and its first button gets the focus, nor when the game gives the focus with `MenuState::focus`.
3. `MenuPressed` says what pressed the button: the keyboard, the mouse or a command of the game.
4. A game sends `MenuCommand`s (previous, next, press, back), and the menu in front does each as the key of the engine that does the same. Sent from a system of the group `MenuControls` of the phase `Input`, a command acts in the same frame.
5. In an app of a `Game`, a system of the game in `MenuControls` that reads the keyboard and sends commands runs after the systems that write the input and the requests for scenes, and before the menus, and the order check finds no system without an order.
6. The examples `platformer` and `sprite-game` play their sound for a move of the focus from `MenuFocusMoved`, once for each move, and give W and S to the menus from a system in `MenuControls`.

## Verification

| Criterion | Tests |
|---|---|
| 1 | `crates/vibe-engine/tests/ui_menu_events.rs`: `req_ui_009_each_move_of_the_focus_is_told_once_in_its_frame`. `crates/vibe-engine/src/ui/tests.rs`: `req_ui_009_a_move_of_the_focus_by_the_keys_is_told_once`, `req_ui_009_a_move_of_the_focus_by_the_mouse_is_told_once` |
| 2 | The same tests |
| 3 | `crates/vibe-engine/tests/ui_menu_events.rs`: `req_ui_009_a_pressed_button_tells_what_pressed_it`. `crates/vibe-engine/src/ui/tests.rs`: `req_ui_009_commands_of_the_game_move_and_press_as_the_keys` |
| 4 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_009_commands_of_the_game_move_and_press_as_the_keys`. `crates/vibe-engine/tests/ui_menu_events.rs`: `req_ui_009_each_move_of_the_focus_is_told_once_in_its_frame`, `req_ui_009_a_pressed_button_tells_what_pressed_it` |
| 5 | `crates/vibe-engine/tests/ui_menu_events.rs`: `req_ui_009_a_system_of_the_game_in_menu_controls_is_ordered` |
| 6 | `examples/platformer/tests/play/menus.rs`: `the_game_starts_on_the_title_and_the_keys_start_the_level`, `the_mouse_starts_the_level_and_quits`. `examples/sprite-game/tests/play/menus.rs`: `the_game_starts_on_the_title_and_the_keys_start_it`, `the_mouse_starts_the_game_and_quits` |

The tests of the examples run the game with the order checked.

## Notes

**As built (issue #947).** The logic is `react` in `crates/vibe-engine/src/ui/react.rs`, which gives the button before a move and what moved it; the system `take_menu_input` in `crates/vibe-engine/src/ui/input.rs` sends the events and reads the commands. `Game` orders `do_scene_and_world_requests` before `MenuControls`; `UiPlugin` orders `MenuInput` after it. A system of the group that is added to an app without `Game` states `.after(WindowInput)` itself.

Not covered: gamepads: the engine reads them (REQ-INPUT-021) but not for menus. A game sends `MenuCommand`s from one.
