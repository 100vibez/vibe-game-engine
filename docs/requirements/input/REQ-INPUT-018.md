# REQ-INPUT-018: The motion of the mouse reaches the game only while its window has the focus and holds the cursor

| Field | Value |
|---|---|
| ID | REQ-INPUT-018 |
| Area | Input |
| Priority | High |
| Status | Implemented |
| Source | Issue #851 (second user review) |
| Crates | `vibe-core` |

## Requirement

The window loop SHALL hand the motion of the mouse itself over to the game only while the window has the focus and holds the cursor, and the keys only while the window has the focus.

## Rationale

The system sends the motion of the mouse (`DeviceEvent::MouseMotion`) to a program whatever window the cursor is over and whichever window has the focus. The window loop (`crates/vibe-core/src/window_loop.rs`) handed every one of them over as `WindowReport::RawMotion`. In the demo, the action `Look` is the motion of the mouse, so a person who moved the mouse over the editor, or anywhere on the desktop, turned the view of the game: in a run of the demo on the Room with nothing given to the game, the window got 79 motion reports in its first 6 seconds without holding the cursor, and the view turned by about 5 radians in 15 seconds.

A shipped game turns its view with the mouse only once the player has clicked into its window, which then holds and hides the cursor (REQ-INPUT-011), and stops when the player presses Escape or switches to another window.

## Acceptance criteria

1. While the window does not hold the cursor (`CursorGrab::is_grabbed` is false), the motion of the mouse is not handed over: `Mouse::raw_delta` and the actions of the motion of the mouse stay (0, 0).
2. While the window holds the cursor and has the focus, the motion of the mouse is handed over.
3. From the report that the window lost the focus until the report that it got it back, neither the motion of the mouse nor a key is handed over, also before `CursorGrab` has followed the loss of the focus in the next frame.
4. The focus, the position of the pointer, the buttons of the mouse, the wheel, touches and the size of the window are handed over as before.

## Verification

Unit tests in `crates/vibe-core/src/input_gate.rs`, which hand the reports to the world of an `App` through the gate that the window loop uses:

| Criterion | Test |
|---|---|
| 1, 2 | `req_input_018_the_motion_of_the_mouse_counts_only_while_the_cursor_is_held` |
| 3 | `req_input_018_nothing_of_the_mouse_and_the_keys_counts_without_the_focus` |
| 4 | `req_input_018_the_rest_of_the_input_gets_through_without_the_focus` |

The demo was checked by hand: run as Play runs it, on the Room, with the mouse moved over other windows, its view did not move between 2 and 15 seconds.

## Notes

The window library delivers keys only to the window that has the focus; criterion 3 holds that also for a platform that does not. A game that wants to follow the pointer without holding it reads `Mouse::delta` and `Mouse::position`, which are not changed by this requirement.
