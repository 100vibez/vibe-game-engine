# REQ-INPUT-003: Raw mouse motion is available while the cursor is grabbed

| Field | Value |
|---|---|
| ID | REQ-INPUT-003 |
| Area | Input |
| Priority | High |
| Status | Implemented |
| Source | Finding #11, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-input`, `vibe-core` |

## Requirement

The engine SHALL report relative mouse motion from the device while the cursor is grabbed or hidden, independent of the cursor position.

## Rationale

Before #480, the window loop (`crates/vibe-core/src/window_loop.rs`) handled only `WindowEvent::CursorMoved` and did not read `DeviceEvent::MouseMotion`. With a grabbed cursor the position stops changing at the window edge, so first-person camera control stalled.

## Acceptance criteria

1. `DeviceEvent::MouseMotion` is accumulated into a raw delta that is reset each frame.
2. With the cursor grabbed, continued movement in one direction keeps producing a non-zero delta.
3. The raw delta and the cursor-position delta are exposed separately and documented.

## Verification

Unit tests in `vibe-core` and `vibe-input`, and a manual check with a grabbed cursor:

| Criterion | Verification |
|---|---|
| 1 | `req_input_003_the_motion_of_the_device_is_reported` in `crates/vibe-core/src/window_loop.rs`: the motion becomes a `WindowReport`. `req_input_003_the_raw_delta_is_the_sum_of_the_motion_of_a_frame` in `crates/vibe-input/src/mouse.rs`: it is summed, and reset for the next frame |
| 2 | `req_input_003_raw_motion_goes_on_while_the_cursor_stays_in_place` in `crates/vibe-input/tests/systems.rs` sends device motion in one direction in five frames while the reported cursor position stays the same. **Open:** the manual check with a cursor that a window really grabs |
| 3 | `req_input_003_the_raw_delta_and_the_cursor_delta_are_separate` in `crates/vibe-input/src/mouse.rs`; `Mouse::raw_delta`, `Mouse::delta` and the page [Input](../../systems/input.md) describe the difference |

The manual check needs a person, and a game that grabs the cursor. Since #564 a game does that with `CursorGrab` (REQ-INPUT-011). No test shows that a system sends device motion while its cursor is grabbed, so the status is `Implemented` and not `Verified`.

## Notes

**As built.** Raw motion reaches the input systems as `WindowReport::RawMotion`, like the other input ([ADR-0012](../../decisions/ADR-0012-ecs-border.md), [REQ-CORE-013](../core/REQ-CORE-013.md)). `Mouse::raw_delta` has the unit of the device, which the window library does not specify. Since #851 the motion is handed over only while the window has the focus and holds the cursor ([REQ-INPUT-018](REQ-INPUT-018.md)): the system reports it also while the cursor is over another window.
