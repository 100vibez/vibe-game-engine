# REQ-UI-003: The keys and the mouse move the focus of a menu and press its buttons

| Field | Value |
|---|---|
| ID | REQ-UI-003 |
| Area | UI |
| Priority | High |
| Status | Verified |
| Source | Issue #579; [ADR-0029](../../decisions/ADR-0029-game-ui.md) |
| Crates | `vibe-engine` |

## Requirement

The menu in front SHALL move its focus and press its buttons with the keyboard and the mouse, and SHALL tell the game the name of each button that is pressed.

## Rationale

Shipped engines have one control with the focus, keys that move it and press it, and the mouse beside them (ADR-0029, "How shipped engines do it"). A player of the demo uses both.

## Acceptance criteria

1. When a menu starts to take the input, its first button has the focus, unless the game gave the focus to another button while the menu did not take the input.
2. Arrow down and Tab give the focus to the next button, arrow up and Shift+Tab to the one before. After the last button comes the first, and before the first the last. Labels never have the focus.
3. Enter and Space press the button with the focus. Escape presses the button that the menu names for it, and nothing when it names none.
4. When the cursor moves over a button, that button has the focus. A button is pressed when the left mouse button goes down and up over it; not when it goes up over another button, a label, the panel or outside. The cursor is found against the layout at the size of the last picture; without that size, the menu reacts to the keys only.
5. Each pressed button sends one event with the entity of the menu and the name of the button.
6. Of the menus that are shown and have a button, only the one with the highest order reacts. A menu without a button does not react.

## Verification

| Criterion | Tests |
|---|---|
| 1 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_003_the_game_can_give_the_focus_and_a_shown_menu_starts_at_the_first_button`. `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_003_a_menu_sends_the_button_that_the_keys_press`, `req_ui_003_only_the_menu_in_front_reacts` |
| 2 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_003_the_keys_move_the_focus_over_the_buttons` |
| 3 | The same file: `req_ui_003_enter_presses_the_focused_button_and_escape_the_back_button`. `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_003_a_menu_sends_the_button_that_the_keys_press` |
| 4 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_003_the_mouse_focuses_and_clicks_a_button`, `req_ui_003_only_buttons_are_found_under_the_cursor`. `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_003_the_mouse_clicks_a_button_where_it_was_drawn` |
| 5 | `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_003_a_menu_sends_the_button_that_the_keys_press` |
| 6 | The same file: `req_ui_003_only_the_menu_in_front_reacts`. `crates/vibe-engine/src/ui/tests.rs`: `req_ui_003_a_menu_without_buttons_does_not_react` |

The tests of `ui_menus.rs` send what a window reports to an app without a window, as the window loop does.

## Notes

**As built (issue #579).** The logic is `react` in `crates/vibe-engine/src/ui/react.rs`; the system of the phase `Input` is in `crates/vibe-engine/src/ui/input.rs`. The event is `MenuPressed`, and the state `MenuState`.

Not covered: gamepads, which the engine reads (REQ-INPUT-021) but not for menus, and moving the focus to the left and right.
