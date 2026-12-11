# REQ-CORE-003: Startup schedule runs exactly once

| Field | Value |
|---|---|
| ID | REQ-CORE-003 |
| Area | Core runtime |
| Priority | Critical |
| Status | Verified |
| Source | Finding #5, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core` |

## Requirement

The engine SHALL provide a startup schedule whose systems run exactly once, before the first frame's update.

## Rationale

One-time work such as loading the initial scene is implemented as an ordinary per-frame system guarded by a flag (`crates/vibe-engine/src/game.rs:188`). When the work fails the flag is never set, so it is repeated every frame.

This describes the code before this requirement. The engine now loads the initial scene in a system that runs once, before the startup systems (see the Notes), and line 188 of `game.rs` is other code.

## Acceptance criteria

1. A system added to the startup schedule runs once over any number of frames.
2. Startup systems run before any update system in the first frame.
3. A startup system that reports an error is not run again.

## Verification

Tests named `req_core_003_*` in `crates/vibe-core/tests/startup.rs`: a startup system over five frames (criterion 1); the order of the pre-startup systems, the startup systems and the systems of a frame, added in the opposite order (criterion 2); an entity that a startup system spawns through commands is found by a system of the first frame; and a startup system that records a failure is run once over three frames (criterion 3).

## Notes

`App::add_startup_system` adds a startup system. `App::add_pre_startup_system` adds a system that runs once before all of them; the engine loads the initial scene of a game there (REQ-SCENE-008). Both run in the first call of `App::update`.

A startup system has no return value. "Reports an error" in criterion 3 means that it stores the failure in the world, as the loader of the initial scene does (REQ-SCENE-002); whatever a startup system does, it runs once.
