# REQ-SCENE-002: A failed initial scene load is reported once

| Field | Value |
|---|---|
| ID | REQ-SCENE-002 |
| Area | Scene |
| Priority | Critical |
| Status | Verified |
| Source | Finding #5, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-engine` |

## Requirement

When the initial scene cannot be loaded or spawned, the engine SHALL report the error once and SHALL NOT attempt the load again unless the application requests it.

## Rationale

This describes the code before the change. `load_and_spawn_scene_system` returns early on every error path without marking the scene as handled (`crates/vibe-engine/src/game.rs:188-249`), so the file is read, parsed and logged every frame. Combined with the spawner behaviour this spawns all entities again every frame.

## Acceptance criteria

1. With a missing scene file, the load is attempted once and one error is logged over any number of frames.
2. With a scene that fails validation, the world's entity count does not grow over successive frames.
3. The failure is available to the application as a value (resource or event), not only as a log line.

## Verification

Tests named `req_scene_002_*` in `crates/vibe-engine/tests/initial_scene.rs`, on games put together with `Game::into_app` and run with `App::update`. For criterion 1, the scene file is missing in the first frame and is written before three more frames: no frame has an entity of the scene, so the load was tried once. The log line is written in the same place as the one attempt and is not captured by a test. For criterion 2, a scene with a dangling parent is run for four frames and the entities of the world are counted after each. For criterion 3, the tests read the resource `InitialSceneError`: an input error for the missing file, a JSON error for text that is not a scene, and `SceneError::DanglingParent` with the name of the entity.

## Notes

Implemented most simply on top of REQ-CORE-003 and REQ-SCENE-001.

The value is the resource `vibe_engine::InitialSceneError`. Since REQ-SCENE-025 the initial scene is the first request of the resource `Scenes`: the resource `InitialScene` is gone, `InitialSceneError::error` is an `Arc<SceneError>`, and the state of the request `Scenes::initial` has the same error. A game asks for another attempt with `Scenes::load`.
