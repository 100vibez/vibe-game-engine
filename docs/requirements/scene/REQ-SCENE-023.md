# REQ-SCENE-023: Several scenes live in one world, and one is removed without the others

| Field | Value |
|---|---|
| ID | REQ-SCENE-023 |
| Area | Scene |
| Priority | High |
| Status | Proposed |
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

By ADR-0012 these functions take the world type of the engine and give its entity type. They do since the second part of the border of that record (pull request #262), which this work waited for.

Decision 6 of ADR-0011.
