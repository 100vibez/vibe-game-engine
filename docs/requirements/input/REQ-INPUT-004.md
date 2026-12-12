# REQ-INPUT-004: Input is released when the window loses focus

| Field | Value |
|---|---|
| ID | REQ-INPUT-004 |
| Area | Input |
| Priority | High |
| Status | Verified |
| Source | Finding #12, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-input`, `vibe-core` |

## Requirement

When the window loses focus, the engine SHALL release every pressed key, mouse button and touch, and report each as released in that frame.

## Rationale

Before #480, the window loop reported focus as `WindowReport::Focused`, but the input systems (`crates/vibe-input/src/systems.rs`) ignored that report. A key held while switching window could miss its release event, and then stayed pressed.

## Acceptance criteria

1. After a focus-loss event, `pressed` is false for every key and mouse button.
2. Keys that were held report `just_released` in the frame of the focus loss.
3. Regaining focus does not report any key as pressed until a new press event arrives.

## Verification

Tests in `crates/vibe-input/tests/systems.rs` that send reports to an app without a window, unit tests of the release of everything, and unit tests of the window loop in `crates/vibe-core/src/window_loop.rs`:

| Criterion | Test |
|---|---|
| 1, 2 | `req_input_004_losing_the_focus_releases_what_is_held`: a key, a mouse button and a touch. `req_input_004_release_all_releases_the_keys_that_are_down`, `req_input_004_release_all_releases_the_buttons_that_are_down` and `req_input_004_release_all_cancels_every_touch` in the modules of `Keyboard`, `Mouse` and `Touches` |
| 3 | `req_input_004_a_key_is_down_again_only_after_a_new_press`: the reports after the focus is back. `req_input_004_a_key_held_while_the_window_gets_the_focus_is_not_reported_as_pressed`, `req_input_004_a_key_that_came_up_without_the_focus_is_reported_when_pressed_again` and `req_input_004_a_repeated_press_is_not_reported`: what the window loop makes of the key events that come with the focus |

## Notes

**As built.** A touch that the loss of the focus ends has the phase `Cancelled`, at its last position.

Criterion 3 needs a rule in the window loop too. On X11 and Windows the window library sends a press for each key that is down when the window gets the focus, and the system then repeats the press of the key that is held. The loop reports neither: a key that was held at that moment is reported as pressed only after it was released. Presses that the system repeats are not reported at all; they changed no input state before either.
