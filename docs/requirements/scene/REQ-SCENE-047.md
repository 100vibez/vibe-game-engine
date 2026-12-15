# REQ-SCENE-047: An edit of a scene is put on a spawned scene value by value, and what cannot be used is a warning

| Field | Value |
|---|---|
| ID | REQ-SCENE-047 |
| Area | Scene |
| Priority | High |
| Status | Implemented |
| Source | Issue #920; ADR-0115, step 1, options 2.1 and 3.1; ADR-0120 |
| Crates | `vibe-scene` |

## Requirement

`SceneSpawner::apply_edit` SHALL find each changed entity of a `SceneEdit` by its id in the world's `EntityIdMap`, an entity of an instance by its derived id, SHALL set exactly the parts that the edit names, merging a component's patch into the component's data in the world, and SHALL keep every other value; each part that it cannot use SHALL be a warning, and the rest of the edit SHALL apply.

## Rationale

ADR-0115 decided that an edit wins for the values that it changes and the game keeps the rest (option 3.1). Putting a whole entity (`SceneSpawner::update_entity`) would move a body back to where the scene has it when its colour changes, and close a door that the game opened.

## Acceptance criteria

1. A changed field of a component is set, and the other fields keep the values that the world has, also those that the game changed; a changed scale leaves the position that the game gave.
2. The name, the tags and the parent are set; the parent in `Parent`, `ParentId` and the `ChildrenIds` of both parents; a parent of `null` puts the entity under none; a removed component is taken from the entity.
3. An entity that the world does not have, an unknown component, a field that the type does not have, and a setting of the scene named as a component of an entity are each a warning; the known fields and the other parts are set. The settings that the engine reads travel in the edit's `settings` since REQ-SCENE-049, and the game puts them into its resources (REQ-CORE-023).
4. An entity of an instance is found by its derived id.

## Verification

Unit tests `req_scene_047_*` in `crates/vibe-scene/src/edits/tests.rs`.

## Notes

The entities that an edit removes and adds are REQ-SCENE-048; they are removed and added before the changed entities are changed.


A field that is `null` after a change is removed by the merge patch (RFC 7386); the type reads it as left out. A type registered with `register_spawner` cannot be read back, so a change of it is a warning (ADR-0120).
