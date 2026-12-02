# REQ-CORE-003: Startup schedule runs exactly once

| Field | Value |
|---|---|
| ID | REQ-CORE-003 |
| Area | Core runtime |
| Priority | Critical |
| Status | Proposed |
| Source | Finding #5, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core` |

## Requirement

The engine SHALL provide a startup schedule whose systems run exactly once, before the first frame's update.

## Rationale

One-time work such as loading the initial scene is implemented as an ordinary per-frame system guarded by a flag (`crates/vibe-engine/src/game.rs:188`). When the work fails the flag is never set, so it is repeated every frame.

## Acceptance criteria

1. A system added to the startup schedule runs once over any number of frames.
2. Startup systems run before any update system in the first frame.
3. A startup system that reports an error is not run again.

## Verification

Unit test running the app schedule for several frames with a counting startup system.
