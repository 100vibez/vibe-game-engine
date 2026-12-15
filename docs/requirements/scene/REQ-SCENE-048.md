# REQ-SCENE-048: An edit removes entities from a spawned scene with what is under them, and adds entities into the spawn

| Field | Value |
|---|---|
| ID | REQ-SCENE-048 |
| Area | Scene |
| Priority | High |
| Status | Implemented |
| Source | Issue #921; ADR-0115, step 2; ADR-0120 |
| Crates | `vibe-scene` |

## Requirement

`SceneSpawner::apply_edit` SHALL first remove each entity of the edit's `removed` that the world has, with every entity under it but the entities of scenes whose ids are not removed, then spawn the entities of its `added` into the spawn that it is given, a parent before the entities under it, and then change the entities of its `changed`; an added entity that cannot be spawned SHALL be a warning, and the rest of the edit SHALL apply.

## Rationale

Step 1 of ADR-0115 sent the values that changed, and left the entities that were added, removed, enabled and disabled in the editor for the next Play: the spawner leaves a disabled entity out (REQ-SCENE-005), so for a running game enabling an entity adds it and disabling removes it (ADR-0120). Removing an entity from the world takes every entity under it (`World::despawn`); an entity that the game made in code under a removed entity of the scene goes with it, as removing a parent does. An entity of a scene under it whose id stays in the scene, as the entities that the user put under an instance whose scene changed, stays and is put under its parent of the scene again.

## Acceptance criteria

1. An added entity is in the world with its components, in the spawn that `apply_edit` is given (`InScene`), under its parent (`Parent`, `ParentId` and the parent's `ChildrenIds`); removing that spawn removes it too.
2. An added entity whose parent comes after it in `added` is spawned under that parent; `SceneEdit::between` gives a parent before the entities under it.
3. A removed entity is gone with the entities under it, those that the game made among them; its id is out of `EntityIdMap` and of its spawn; enabled again, it and its children are back, under the same parent.
4. An entity that is removed and added in one edit (an instance whose scene changed) is spawned anew with its new data, and an entity of the scene under it that is not removed stays under it.
5. `SceneEdit::between_with_instances` puts the entities of the instances of both scenes in: an added instance comes with its entities by their derived ids (REQ-SCENE-019) and without the field `instance`, and a removed instance takes them along.
6. An added entity whose id the world has, whose parent the world does not have and that is not added, or an entity under such an entity, is a warning and is not added; without the spawn, every added entity is a warning that says that the scene of Play is not in the game.
7. The edit with `removed` and `added` is written as JSON in the form of ADR-0120 and read back the same.

## Verification

Unit tests `req_scene_048_*` in `crates/vibe-scene/src/edits/structure_tests.rs`.
