# REQ-SCENE-023: Several scenes live in one world, and one is removed without the others

| Field | Value |
|---|---|
| ID | REQ-SCENE-023 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #244; step 1 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

The engine SHALL be able to spawn several scenes into one world, SHALL know for each entity which spawn it came from, and SHALL remove the entities of one spawn and no others.

## Rationale

`SceneSpawner::spawn` returns a map of the ids of one scene, and a game keeps one such map. Nothing on an entity says which scene it came from. A level with a scene for the user interface, a world that is loaded in parts (step 3 of ADR-0011) and a change of level that keeps the player all need more than one scene in a world, and a way to take one out.

## Acceptance criteria

1. Spawning a scene returns a handle. Two spawns give two handles.
2. Every entity of a spawn carries a component with the handle, the entities of its instances included.
3. The world has one map from ids to entities, for all its scenes. An entity of any scene is found in it.
4. Removing a spawn by its handle removes its entities that are still alive, and their entries of the map. No other entity is removed: not one of another scene, and not one that the game made in code.
5. An entity of the spawn that the game removed before is not an error when the spawn is removed.
6. Spawning a scene that has an id that is in the world already is refused: the world has no new entity, and the error names the id.
7. The entities of a spawn can be listed by its handle.
8. A handle whose spawn was removed is refused with an error, not with a panic, and not by removing something else.

## Verification

Tests named `req_scene_023_*` in `vibe-scene`: two scenes in one world, removal of one and of the other, an entity made in code, the same scene two times, a handle used two times.

## Notes

`SceneSpawner::spawn` and `despawn` change with this: `spawn` returns the handle and not the map. `vibe-engine` and the tests of the editor that call them change in the same pull request.

Putting the same scene into a world more than once is REQ-SCENE-024.

### As built (issue #411)

`SceneSpawner::spawn`, `spawn_reporting` and `spawn_with` return a `SceneHandle`. The spawner puts the component `InScene` with the handle on every entity. The map is the resource `EntityIdMap` of the world: the spawner makes it at the first spawn and adds to it at each one. `SceneSpawner::entities` lists the entities of a spawn that are alive, in the order of the scene, and `SceneSpawner::despawn` takes the handle.

The errors are `SceneError::IdInWorld`, with the id and the name of the entity of the scene, and `SceneError::NotSpawned`, with the handle.

Three things that the criteria leave open:

- **A child that is not of the spawn.** `World::despawn` removes every entity under an entity. So before a spawn is removed, each entity that is under one of its entities and is not of the spawn loses its parent. It stays in the world, at the top of the hierarchy (criterion 4).
- **An id whose entity is gone.** The id of an entity that the game removed is free: a scene with that id is spawned (criterion 6 speaks of an id that is in the world). When a spawn is removed, the entries of all its ids leave the map, also those of entities that were removed before.
- **A handle belongs to one world.** A handle that is given to another world names no spawn of it, or another spawn. The handle does not know its world.

`Game` no longer inserts the map: the spawner does. A world in which the initial scene failed has no `EntityIdMap`, as before.

Tests: `crates/vibe-scene/tests/scenes_in_one_world.rs`.

By ADR-0012 these functions take the world type of the engine and give its entity type. They do since the second part of the border of that record (pull request #262), which this work waited for.

Decision 6 of ADR-0011.
