# REQ-INPUT-005: A press and release within one frame is observable

| Field | Value |
|---|---|
| ID | REQ-INPUT-005 |
| Area | Input |
| Priority | High |
| Status | Proposed |
| Source | Finding #13, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-input` |

## Requirement

A key or button that is pressed and released between two frames SHALL report both `just_pressed` and `just_released` in the following frame.

## Rationale

The release handler clears `just_pressed` (`crates/vibe-input/src/keyboard.rs:78`, `crates/vibe-input/src/mouse.rs:109`), so a quick tap that completes within one frame is never seen as a press.

## Acceptance criteria

1. Press then release of a key before the frame is read gives `just_pressed == true`, `just_released == true` and `pressed == false`.
2. The same holds for mouse buttons.
3. Both flags are cleared before the input of the next frame is written.

## Verification

Unit tests on `Keyboard` and `Mouse`.

## Notes

Criterion 3 already holds: the systems that write `Keyboard` and `Mouse` clear both flags before they read the reports of the frame (`crates/vibe-input/src/systems.rs`).
