# REQ-UI-004: A menu takes the input that it uses from the game, and asks for the cursor

| Field | Value |
|---|---|
| ID | REQ-UI-004 |
| Area | UI |
| Priority | High |
| Status | Verified |
| Source | Issues #579 and #615; [ADR-0029](../../decisions/ADR-0029-game-ui.md) |
| Crates | `vibe-core`, `vibe-input`, `vibe-engine` |

## Requirement

While a menu takes the input, the systems of the game that run after it SHALL NOT see the input that the menu takes, and the engine SHALL say that the cursor is needed and give back the cursor that the game holds.

## Rationale

Without it, Enter on a pause menu also makes the player jump, and a click on Resume also fires. Godot keeps an event that the interface used from the game, Unreal has an input mode for the interface only, and CommonUI sends input to the menu on top (ADR-0029).

## Acceptance criteria

1. While a modal menu takes the input, the systems after it read every key and mouse button as up, not pressed and not released, and the motion of the cursor, the motion of the mouse and the wheel as zero. The position of the cursor is not changed. A menu is modal unless it says otherwise.
2. A menu that is not modal takes only arrow up and down, Tab, Enter, Space, Escape when it names a button for Escape, and the left mouse button while the cursor is over its panel or the menu holds a button down. Every other key reaches the game.
3. What was taken is back in the next frame in which no menu takes it. A key that is still down then reads as down.
4. The engine has a resource that is true in each frame in which a menu takes the input, and false in the others.
5. A menu without a button takes nothing.
6. While a menu takes the input, the cursor that the game holds (REQ-INPUT-011) is shown and free, and a system of the phase `Update` reads it as not held, from the first frame in which the menu takes the input. In the first frame in which no menu takes it, the cursor is held again, unless in between the game gave it back, the window lost the focus or the release key went down.

## Verification

| Criterion | Tests |
|---|---|
| 1 | `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_004_a_modal_menu_takes_all_input_from_the_game`. `crates/vibe-input/tests/taking.rs`: `req_ui_004_a_taken_key_reads_as_up_until_the_next_frame`, `req_ui_004_a_taken_mouse_reads_as_still_until_the_next_frame` |
| 2 | `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_004_a_menu_that_is_not_modal_takes_only_what_it_uses` |
| 3 | The same file: `req_ui_004_a_modal_menu_takes_all_input_from_the_game`. `crates/vibe-input/tests/taking.rs`, both tests |
| 4, 5 | `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_004_a_menu_wants_the_cursor_while_it_takes_input` |
| 6 | `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_004_the_held_cursor_is_free_while_a_menu_takes_input`. `crates/vibe-core/src/cursor_grab.rs`: `req_ui_004_a_suspended_grab_frees_the_cursor_and_comes_back_after`, `req_ui_004_the_focus_and_the_release_key_win_over_a_suspension` |

## Notes

**As built (issue #579).** `Keyboard::take`, `Keyboard::take_all`, `Mouse::take` and `Mouse::take_all` in `vibe-input`; the resource is `MenuWantsCursor`. Actions (`InputActions`) read the keyboard and the mouse, so they follow.

**As built (issue #615).** `CursorGrab` keeps what the game asked for apart from a suspension: `set_suspended` and `is_suspended`, and `is_grabbed` is true only when the game asks and the grab is not suspended. The system `free_cursor_for_menu` of `UiPlugin` runs in the group `MenuInput`, right after `take_menu_input`, and suspends the grab while `MenuWantsCursor` is true. So every system of `Update` in that frame sees the cursor free, and the system of the phase `Collect` tells the window in the same frame. A menu that a system of `Update` shows or hides changes the cursor in the next frame, as it changes `MenuWantsCursor`. A game no longer releases the cursor for its menus; a game whose pause menu should give the hold back when it closes sets no release key, or one that the menu does not use.
