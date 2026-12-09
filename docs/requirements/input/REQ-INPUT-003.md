# REQ-INPUT-003: Raw mouse motion is available while the cursor is grabbed

| Field | Value |
|---|---|
| ID | REQ-INPUT-003 |
| Area | Input |
| Priority | High |
| Status | Proposed |
| Source | Finding #11, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-input`, `vibe-core` |

## Requirement

The engine SHALL report relative mouse motion from the device while the cursor is grabbed or hidden, independent of the cursor position.

## Rationale

Only `WindowEvent::CursorMoved` is handled (`crates/vibe-core/src/window_loop.rs:49`); `DeviceEvent::MouseMotion` is not read. Raw motion would reach the input systems as a `WindowReport`, like the cursor position. With a grabbed cursor the position stops changing at the window edge, so first-person camera control stalls.

## Acceptance criteria

1. `DeviceEvent::MouseMotion` is accumulated into a raw delta that is reset each frame.
2. With the cursor grabbed, continued movement in one direction keeps producing a non-zero delta.
3. The raw delta and the cursor-position delta are exposed separately and documented.

## Verification

Unit test on the accumulation; manual check with a first-person example for the grabbed case.
