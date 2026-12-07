# REQ-SCENE-022: A component can refer to another entity of its scene

| Field | Value |
|---|---|
| ID | REQ-SCENE-022 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #244; step 1 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

A component of a scene SHALL be able to name another entity of the scene by its id, and the spawned component SHALL hold that entity.

## Rationale

Only `parent` can name another entity today. A door that opens with a switch, a camera that follows a character and a joint between two bodies all need a component that names an entity. In a file the name is the id of the scene; in the world it is the entity. Inside an instance the id of the file is not the id in the world (REQ-SCENE-019), so a game cannot do this itself by looking ids up after the spawn.

## Acceptance criteria

1. A type of `vibe-scene` for a field of a component is written in a scene as the id of an entity and holds the entity of the running world after the spawn: the entity type of the engine (ADR-0012).
2. The entity that is named can be written before or after the one that names it.
3. Inside a source, the id is the id in the source. In each instance it becomes the entity of that instance.
4. An id that no entity of the scene has gives one warning that names the entity and the component. The component is left out and the rest is spawned.
5. A type of a game with such a field is registered like any other type (REQ-SCENE-006).

## Verification

Tests named `req_scene_022_*` in `vibe-scene`, with a test component that has such a field: in one scene, in two instances of one source, and with an unknown id.

## Notes

An entity of a source cannot name an entity outside its source. An outer scene can set such a field with a change (REQ-SCENE-020), with the id of the outer scene.

No built-in component has such a field today.
