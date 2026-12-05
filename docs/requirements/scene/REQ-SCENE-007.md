# REQ-SCENE-007: The UUID hierarchy components of a spawned entity match the scene

| Field | Value |
|---|---|
| ID | REQ-SCENE-007 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #51; `SceneSpawner::spawn_entity_data` and `SceneSpawner::spawn` in `crates/vibe-scene/src/spawner.rs` |
| Crates | `vibe-scene`, `vibe-core` |

## Requirement

After a scene is spawned, the `ChildrenIds` of every spawned entity SHALL hold the UUIDs of its spawned children and its `ParentId` SHALL hold the UUID of its parent, in agreement with its `Children` and `Parent`.

## Rationale

`SceneSpawner::spawn_entity_data` gives every entity `ParentId::new(entity_data.parent)` and `ChildrenIds::default()`. The second pass of `SceneSpawner::spawn` adds `Parent` and `Children` but never writes `ChildrenIds`, so that component is empty on every entity, also on one that has children. `crates/vibe-core/README.md` describes it as "Serializable children UUIDs". Code that reads it gets a wrong answer without an error.

## Acceptance criteria

1. A parent with two children in the document spawns with a `ChildrenIds` that holds the two UUIDs, in the order of the entities in the document.
2. An entity with no children spawns with an empty `ChildrenIds`.
3. For every spawned entity, mapping `ChildrenIds` through the `EntityIdMap` gives the same entities, in the same order, as its `Children`; an entity with an empty `ChildrenIds` has no `Children` or an empty one.
4. For every spawned entity, `ParentId` is `None` exactly when the entity has no `Parent`, and otherwise maps through the `EntityIdMap` to the entity in `Parent`.
5. Spawning does not panic for any `SceneDocument`; every failure is returned as a `SceneError`.

## Verification

Tests named `req_scene_007_*` in `crates/vibe-scene/tests/spawner.rs`, on a document with a root, two children and one grandchild: the ids and their order (criteria 1 and 2), also when the document lists a child before its parent, and the agreement of `ParentId` and `ChildrenIds` with `Parent` and `Children` for every entity of the world (criteria 3 and 4). Criterion 5 is checked by these tests, by the failure tests of REQ-SCENE-001 and by the code limits check, which counts bare `.unwrap()` outside tests: `crates/vibe-scene/src/spawner.rs` and `crates/vibe-scene/src/validate.rs` have none.

## Notes

Design choice: `ChildrenIds` is filled. The alternative is to remove `ChildrenIds` from `vibe-core` and from the spawner: nothing in the workspace reads it today, and `ParentId` alone describes the hierarchy. It is kept here because it is part of the public API of `vibe-core` and filling it costs one more write in a pass that already exists.

Criterion 5 covers the bare `.unwrap()` on `id_map.get_entity(entity_data.id)` in the second pass of `SceneSpawner::spawn`. The first pass inserts every id of the document into the map, so the value is present and the call does not fail today. It still breaks the rule of `CONTRIBUTING.md` against bare `.unwrap()` in library code, and it is to be replaced by an error return in the same change.

`SceneSpawner::update_entity` writes `ParentId` but changes neither `Parent`, `Children` nor `ChildrenIds`, so the two views can disagree after it. That function is not covered here; REQ-CORE-004 covers the consistency of `Parent` and `Children`.

REQ-SCENE-004 decides which entities are spawned; "children" above means spawned children.
