# REQ-INPUT-004: Input is released when the window loses focus

| Field | Value |
|---|---|
| ID | REQ-INPUT-004 |
| Area | Input |
| Priority | High |
| Status | Proposed |
| Source | Finding #12, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-input` |

## Requirement

When the window loses focus, the engine SHALL release every pressed key, mouse button and touch, and report each as released in that frame.

## Rationale

The window loop reports focus as `WindowReport::Focused` (`crates/vibe-core/src/window_loop.rs:39`), but the input systems ignore that report (`crates/vibe-input/src/systems.rs:33-61`). A key held while switching window never receives its release event and stays pressed.

## Acceptance criteria

1. After a focus-loss event, `pressed` is false for every key and mouse button.
2. Keys that were held report `just_released` in the frame of the focus loss.
3. Regaining focus does not report any key as pressed until a new press event arrives.

## Verification

Unit tests on `Keyboard` and `Mouse` for a release-all operation, plus a test of the event handler.
