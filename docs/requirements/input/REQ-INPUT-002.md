# REQ-INPUT-002: Mouse delta is the total movement in the frame

| Field | Value |
|---|---|
| ID | REQ-INPUT-002 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Finding #11, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-input`, `vibe-core` |

## Requirement

The per-frame mouse delta SHALL be the sum of all movement received during the frame, and the first movement event after startup or after the cursor re-enters the window SHALL NOT produce a jump.

## Rationale

Before #480, `Mouse::process_motion` (`crates/vibe-input/src/mouse.rs`) overwrote the delta with each event, so only the last event of a frame counted. The first event computed a delta from (0, 0).

## Acceptance criteria

1. Three motion events of +1, +2 and +3 pixels in one frame give a delta of 6.
2. The first motion event after creation gives a delta of zero.
3. The delta is zero in a frame with no motion events.

## Verification

Unit tests in `crates/vibe-input/src/mouse.rs`, and tests in `crates/vibe-input/tests/systems.rs` that send reports to an app without a window:

| Criterion | Test |
|---|---|
| 1 | `req_input_002_the_delta_is_the_sum_of_the_motions_of_a_frame` |
| 2 | `req_input_002_the_first_motion_after_creation_gives_no_delta` |
| 3 | `req_input_002_the_delta_is_the_sum_of_the_motions_of_a_frame`, after the frame values are cleared, and `req_core_013_the_mouse_is_written_from_reports_and_its_frame_values_are_cleared`, in a frame without reports |
| The requirement's sentence on re-entry | `req_input_002_the_first_motion_after_the_cursor_re_enters_gives_no_delta` sends the reports of a cursor that leaves at one edge and comes back at another; `req_input_002_the_cursor_that_enters_or_leaves_is_reported` in `crates/vibe-core/src/window_loop.rs` checks that the window's events become these reports |

## Notes

**As built.** The window loop reports that the cursor entered or left the window as `WindowReport::PointerEntered` and `WindowReport::PointerLeft`. Both are used, because a window that gets the focus may report a cursor position while the cursor is outside it.

Criterion 3 held before #480 too.
