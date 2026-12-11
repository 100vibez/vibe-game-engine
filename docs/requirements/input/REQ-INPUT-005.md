# REQ-INPUT-005: A press and release within one frame is observable

| Field | Value |
|---|---|
| ID | REQ-INPUT-005 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Finding #13, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-input` |

## Requirement

A key or button that is pressed and released between two frames SHALL report both `just_pressed` and `just_released` in the following frame.

## Rationale

Before #480, the release of a key or button cleared `just_pressed` (`crates/vibe-input/src/keyboard.rs`, `crates/vibe-input/src/mouse.rs`), so a quick tap that completed within one frame was never seen as a press.

## Acceptance criteria

1. Press then release of a key before the frame is read gives `just_pressed == true`, `just_released == true` and `pressed == false`.
2. The same holds for mouse buttons.
3. Both flags are cleared before the input of the next frame is written.

## Verification

Unit tests in `crates/vibe-input/src/keyboard.rs` and `crates/vibe-input/src/mouse.rs`, and a test in `crates/vibe-input/tests/systems.rs` that sends reports to an app without a window:

| Criterion | Test |
|---|---|
| 1 | `req_input_005_a_tap_within_a_frame_shows_as_pressed_and_released`, and `req_input_005_a_tap_between_two_frames_is_seen_in_one_frame` as a system of the game sees it |
| 2 | `req_input_005_a_click_within_a_frame_shows_as_pressed_and_released` |
| 3 | `req_input_005_a_tap_between_two_frames_is_seen_in_one_frame`: the frame after the tap has neither flag |

## Notes

**As built.** The opposite order is seen too: a key that was held, and is released and pressed again within one frame, is just released, just pressed and pressed (`req_input_005_a_release_and_a_new_press_within_a_frame_show_as_both`).

Criterion 3 held before #480 too: the systems that write `Keyboard` and `Mouse` clear both flags before they read the reports of the frame (`crates/vibe-input/src/systems.rs`).
