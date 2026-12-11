# REQ-SCENE-022: A component can refer to another entity of its scene

| Field | Value |
|---|---|
| ID | REQ-SCENE-022 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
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

### As built (issue #438)

The type is `EntityRef`. In a scene it is the id of an entity, as text. After the spawn `EntityRef::entity()` gives the entity and `EntityRef::id()` the id that it has in the world. Code makes one with `EntityRef::new(id, entity)`. It is written back as the id.

**Reading.** The spawner makes all the entities of a scene first and reads their components after that, so an id can name an entity that is written later (criterion 2). While the components are read, an `EntityRef` finds its entity among the spawned entities of that scene. `SceneSpawner::update_entity` reads it against all the entities of the world. Read anywhere else, it is an error of the data.

**In an instance** (criterion 3). When the entities of a source are put in, every text in the data of their components that is the id of an entity of that source is replaced by the derived id. The same is done in the data that the changes of an instance inside the source set or add, and for a scene that is spawned from code as an instance (REQ-SCENE-024). The data does not say which fields are an `EntityRef`, so any text that is the id of an entity of the same file is taken as naming it. The changes of a scene around are applied after this, so their ids are those of the scene around, as the note above says.

**An unknown id** (criterion 4) gives the warning `SpawnProblem::InvalidData`, with the id in its text, the entity and the component. An entity that is not enabled is not spawned, so naming it gives the same warning.

**Different from the note above.** An id in a source that is not an id of the source is left as it is. If the scene that is spawned has an entity that is written with that id, the reference names it. So a source can name an entity of the outermost scene. A test states this.

Tests: `crates/vibe-scene/tests/instances/references.rs`.
