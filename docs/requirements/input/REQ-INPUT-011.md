# REQ-INPUT-011: The cursor is held in the window only while the game asks and the window has the focus

| Field | Value |
|---|---|
| ID | REQ-INPUT-011 |
| Area | Input |
| Priority | High |
| Status | Implemented |
| Source | Issue #564; item G5 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0024](../../decisions/ADR-0024-actions-with-a-value.md) |
| Crates | `vibe-core`, `vibe-input` |

## Requirement

The window SHALL hold and hide the cursor from the moment the game asks for it until the game gives it back, the window loses the focus, or a release key that the game set goes down.

## Rationale

A first-person game turns its camera with the mouse. The cursor has to stay in the window, or a click lands in another window, and it has to be hidden. Before #564 the engine had no function for that (REQ-INPUT-003, REQ-INPUT-007). A game could call the window library through `WindowHandle::window`, and then had to give the cursor back itself when the player switched to another window. Godot calls the mode `MOUSE_MODE_CAPTURED`, Unity `CursorLockMode.Locked`.

## Acceptance criteria

1. The cursor is not held until the game asks. After the game asks, it is held until the game gives it back. While a menu takes the input, it is free, and held again after the menu (REQ-UI-004, criterion 6).
2. When the window loses the focus, the cursor is given back. While the window does not have the focus, asking does nothing. When the focus returns, the cursor stays free until the game asks again.
3. With a release key set, the press of that key gives the cursor back. Without one, no key does. The release of the key, and other keys, do not.
4. A system of the phase `Update` sees the state that follows from what the window reported for its frame.
5. To hold the cursor, the window is asked to lock it in place, and to keep it inside the window when it cannot lock it. The cursor is hidden when the window holds it, and stays visible when the window refuses both. To give it back, the window frees and shows it.
6. On macOS, Windows and Linux, a game that asks for the cursor has it held and hidden, and the camera turns with the mouse as far as it is moved; after Alt+Tab or Cmd+Tab the cursor is free and visible.

## Verification

Unit tests in `crates/vibe-core/src/cursor_grab.rs`, a test in `crates/vibe-input/tests/mouse_look.rs` with an app without a window, and a manual check:

| Criterion | Verification |
|---|---|
| 1 | `req_input_011_the_cursor_is_grabbed_from_grab_to_release` |
| 2 | `req_input_011_losing_the_focus_gives_the_cursor_back_until_the_game_asks_again` |
| 3 | `req_input_011_the_release_key_gives_the_cursor_back_when_the_game_set_one` |
| 2, 3, 4 | `req_input_011_the_cursor_is_given_back_with_the_focus_and_the_release_key`, through the reports of the window |
| 5 | `req_input_011_the_window_locks_or_confines_and_hides_the_cursor`, with a fake window that takes only some modes |
| 6 | **Open:** a person runs a game with a window on each system |

Criterion 6 needs a person and a real window, so the status is `Implemented` and not `Verified`.

## Notes

**As built (#564).** The state is the resource `CursorGrab` of `vibe-core`, which `App::new` inserts and `vibe-input` and the prelude of `vibe-engine` give too: `grab`, `release`, `is_grabbed`, `set_release_key`, `release_key`. A system of the phase `Input` follows the focus and the release key from `WindowReport`. A system of the phase `Collect` tells the window when the state changed, through `Window::set_cursor_grab` and `Window::set_cursor_visible`: `Locked` first, then `Confined`. The window library has only `Locked` on macOS and the web, only `Confined` on Windows and X11, and both on Wayland. When the window refuses both, the reason is written to the log.

The state stays the same when the window refuses: `is_grabbed` says what the game asked for and the rules allow. Since #615, the menus of `vibe-engine` suspend the grab while one takes the input (`set_suspended`, `is_suspended`); what the game asked for is kept, and the focus and the release key still give it back meanwhile. The motion of the mouse while the cursor is held is `Mouse::raw_delta`, or an action of REQ-INPUT-010.
