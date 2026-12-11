# REQ-INPUT-002: Mouse delta is the total movement in the frame

| Field | Value |
|---|---|
| ID | REQ-INPUT-002 |
| Area | Input |
| Priority | High |
| Status | Proposed |
| Source | Finding #11, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-input` |

## Requirement

The per-frame mouse delta SHALL be the sum of all movement received during the frame, and the first movement event after startup or after the cursor re-enters the window SHALL NOT produce a jump.

## Rationale

`process_motion` overwrites the delta with each event (`crates/vibe-input/src/mouse.rs:93`), so only the last event of a frame counts. The first event computes a delta from (0, 0).

## Acceptance criteria

1. Three motion events of +1, +2 and +3 pixels in one frame give a delta of 6.
2. The first motion event after creation gives a delta of zero.
3. The delta is zero in a frame with no motion events.

## Verification

Unit tests on `Mouse` feeding sequences of motion events and frame resets.

## Notes

Criterion 3 already holds: the system that writes `Mouse` clears the delta before it reads the reports of the frame. `req_core_013_the_mouse_is_written_from_reports_and_its_frame_values_are_cleared` in `crates/vibe-input/tests/systems.rs` checks it.

The unit test `test_mouse_position_and_delta` in `crates/vibe-input/src/mouse.rs` expects the jump of criterion 2: the first motion to (100, 200) gives a delta of (100, 200). It changes with criterion 2.
