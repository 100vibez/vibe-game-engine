# REQ-SCENE-005: A spawned entity carries the tags of its scene entity

| Field | Value |
|---|---|
| ID | REQ-SCENE-005 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #51; `SceneSpawner::spawn_entity_data` in `crates/vibe-scene/src/spawner.rs` |
| Crates | `vibe-core`, `vibe-scene` |

## Requirement

Scene spawning SHALL give each spawned entity the tags of its scene entity in a component that a system can query.

## Rationale

`EntityData` has a `tags` list, and the scene builder writes it with `EntityBuilder::tag` and `EntityBuilder::tags` (`crates/vibe-scene/src/builder.rs`). `SceneSpawner::spawn_entity_data` does not read it, and no crate defines a component for tags. A system cannot ask the world for "every entity tagged `enemy`". The only way to read a tag in a game is to look the entity up in the `SceneDocument` resource through `EntityIdMap`.

## Acceptance criteria

1. An entity with the tags `enemy` and `boss` in the document spawns with a tag component that reports both tags and reports no other tag.
2. The component keeps the order of the tags in the document.
3. An entity with no tags in the document reports no tag.
4. A query over the tag component, filtered by one tag, returns exactly the spawned entities that have that tag.
5. `SceneSpawner::update_entity` replaces the tags of the entity with those of the given `EntityData`.

## Verification

To be written. Unit tests on `SceneSpawner::spawn` and `SceneSpawner::update_entity` in `crates/vibe-scene/tests/spawner.rs`, named `req_scene_005_*`.

## Notes

Whether an entity with no tags gets an empty component or no component is left to the implementation; criterion 3 holds in both cases.

Tag comparison is exact and case-sensitive, as in `EntityData::has_tag`.
