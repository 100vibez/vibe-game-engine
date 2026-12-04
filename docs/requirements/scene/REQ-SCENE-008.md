# REQ-SCENE-008: The initial scene exists before any system of the game runs

| Field | Value |
|---|---|
| ID | REQ-SCENE-008 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #51; `Game::plugin`, `Game::run` and `load_and_spawn_scene_system` in `crates/vibe-engine/src/game.rs` |
| Crates | `vibe-engine`, `vibe-core` |

## Requirement

When a `Game` has an initial scene, the engine SHALL finish loading and spawning it before the first run of any system that the game added.

## Rationale

`Game::plugin` builds the plugin of the game at once, so its systems are added to the schedule first. `Game::run` then adds `DefaultPlugins` and, last, `load_and_spawn_scene_system`. All of them are in the one schedule of `App`, with no order declared between them. In the first frame a system of the game can run before the load system: its queries find no entity, and the `SceneDocument` and `EntityIdMap` resources do not exist yet. A system that does its setup on its first run, for example finding the player entity, has to test for an empty world in every frame.

REQ-CORE-003 gives the engine a startup schedule. It does not say that the scene is loaded there, nor that the scene is loaded before the startup systems of the game.

## Acceptance criteria

1. A system added by a plugin given to `Game::plugin` finds the entities of the initial scene in its first run.
2. The same system finds the `SceneDocument` and `EntityIdMap` resources in its first run.
3. A startup system of the game (REQ-CORE-003) finds the entities and the two resources.
4. Criteria 1 to 3 hold for `SceneSource::File`, `SceneSource::Embedded` and `SceneSource::Document`.
5. When the load fails, the systems of the game still run, and the failure value of REQ-SCENE-002 exists before their first run.
6. The result does not depend on whether `Game::plugin` is called before or after `Game::scene`.

## Verification

To be written. Integration tests in `crates/vibe-engine/tests/initial_scene.rs`, named `req_scene_008_*`: a game plugin whose system records, in a resource, what it found on its first run; the test runs one frame and reads the record. `Game::run` opens a window and does not return, so the tests need a way to assemble the same `App` without the window and call `App::update`; that way does not exist yet.

## Notes

Depends on REQ-CORE-003; implemented most simply by loading the scene in the startup schedule, ahead of the startup systems of the game.

The requirement is in the Scene area, like REQ-SCENE-002, because it states when the scene is loaded. The alternative is a Core requirement on the order in which `Game` builds plugins.

The same build order has a second effect that is not covered here: the `build` function of a game plugin runs before `DefaultPlugins` is added, so it cannot see a resource that those plugins insert.
