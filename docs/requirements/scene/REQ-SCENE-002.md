# REQ-SCENE-002: A failed initial scene load is reported once

| Field | Value |
|---|---|
| ID | REQ-SCENE-002 |
| Area | Scene |
| Priority | Critical |
| Status | Proposed |
| Source | Finding #5, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-engine` |

## Requirement

When the initial scene cannot be loaded or spawned, the engine SHALL report the error once and SHALL NOT attempt the load again unless the application requests it.

## Rationale

`load_and_spawn_scene_system` returns early on every error path without marking the scene as handled (`crates/vibe-engine/src/game.rs:188-249`), so the file is read, parsed and logged every frame. Combined with the spawner behaviour this spawns all entities again every frame.

## Acceptance criteria

1. With a missing scene file, the load is attempted once and one error is logged over any number of frames.
2. With a scene that fails validation, the world's entity count does not grow over successive frames.
3. The failure is available to the application as a value (resource or event), not only as a log line.

## Verification

Integration test running several frames with a missing file and with an invalid embedded scene.

## Notes

Implemented most simply on top of REQ-CORE-003 and REQ-SCENE-001.
