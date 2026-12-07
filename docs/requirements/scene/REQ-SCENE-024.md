# REQ-SCENE-024: A scene can be spawned from code as an instance, any number of times

| Field | Value |
|---|---|
| ID | REQ-SCENE-024 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #244; step 1 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

A program SHALL be able to spawn a scene as an instance with an id that it gives, and the ids of the spawned entities SHALL be derived from that id.

## Rationale

A game makes things while it runs: a shot, an enemy, a coin. Each is the same small scene many times. By REQ-SCENE-023 the same scene cannot be spawned two times as it is, because the ids would be the same.

## Acceptance criteria

1. A function spawns a scene with an instance id and a transform. The ids of the entities are derived by the rule of REQ-SCENE-019.
2. The entities of the scene that have no parent are placed by the transform.
3. The same scene is spawned many times with different instance ids, into one world.
4. The function returns a handle, and REQ-SCENE-023 holds for it: the entities carry it and are removed by it.
5. A second function takes no id and makes a new one each time.
6. An instance id that gives an id that is in the world already is refused, as in REQ-SCENE-023.

## Verification

Tests named `req_scene_024_*` in `vibe-scene`: one scene a hundred times, the ids, the transforms, and the removal of one.

## Notes

The cost of spawning one small scene many times in a frame is not set here. The source is read once and kept by the caller.

Whether there is a root entity for such an instance, as there is for an instance in a file, is left to the design.
