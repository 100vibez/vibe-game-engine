# REQ-INPUT-010: An action gives the motion of the mouse times a sensitivity

| Field | Value |
|---|---|
| ID | REQ-INPUT-010 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Issue #564; item G5 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0024](../../decisions/ADR-0024-actions-with-a-value.md) |
| Crates | `vibe-input` |

## Requirement

An action bound to the motion of the mouse SHALL give the motion of the mouse itself in the frame, times a sensitivity of the binding.

## Rationale

A first-person camera turns with the motion of the mouse, also while the cursor is held in place (REQ-INPUT-003, REQ-INPUT-011). Before #564 a game read `Mouse::raw_delta` and multiplied it by a sensitivity of its own, which a player could not change with the other bindings.

## Acceptance criteria

1. The value is the sum of the motion of the device in the frame (`Mouse::raw_delta`) times the sensitivity, with x to the right and y up.
2. With `invert_y`, a motion up gives a negative y.
3. The position of the cursor and its movement do not count.
4. The value has no limit, and is added to the value of the keys of the same action after their limit of 1 (REQ-INPUT-009).
5. In a frame without motion the value is (0, 0).
6. A system of the phase `Update` reads the motion that the window reported for its frame.

## Verification

Unit tests in `crates/vibe-input/src/action_value.rs`, and a test in `crates/vibe-input/tests/mouse_look.rs` with an app without a window:

| Criterion | Test |
|---|---|
| 1, 2, 3, 5 | `req_input_010_the_motion_of_the_mouse_times_the_sensitivity_with_y_up` |
| 4 | `req_input_010_the_motion_of_the_mouse_has_no_limit_and_adds_to_the_keys` |
| 3, 5, 6 | `req_input_010_a_system_reads_the_motion_of_the_mouse_of_its_frame` sends device motion and a cursor position, and then a frame without either |

## Notes

**As built (#564).** The binding is `InputBinding::MouseMotion { sensitivity, invert_y }`, made with `ActionBindings::with_mouse_motion(sensitivity)`. The unit of the motion is that of the device (REQ-INPUT-003), so a sensitivity for a camera is in radians for each unit; 0.002 is a usual start.

y is up, as for the keys, and not down as in `Mouse::raw_delta`, so that the same action can turn a camera with the mouse and with the arrow keys.
