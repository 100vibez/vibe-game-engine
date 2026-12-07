# REQ-SCENE-020: An instance stores what it changes in its source

| Field | Value |
|---|---|
| ID | REQ-SCENE-020 |
| Area | Scene |
| Priority | High |
| Status | Proposed |
| Source | Issue #244; step 1 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

An instance SHALL be able to carry changes to the entities of its source, and the spawned entities SHALL have the values of the source with those changes applied.

## Rationale

Two crates in a room are the same crate with another colour. Without changes of an instance, the second colour needs a second scene file, which no longer follows the first. With them, the instance stores only the difference, and a change of the source reaches every instance that did not change that value.

## Acceptance criteria

1. An instance can have a list `overrides`. Each entry names an entity of the source by its id in the source. For an entity of an instance inside the source, it gives the ids along the way: the inner instance, then the entity.
2. An entry can set fields of a component: the fields that it names take its values, and the other fields keep the values of the source.
3. An entry can add a component that the entity does not have in the source, and can remove one that it has.
4. An entry can set the name, the position, the rotation, the scale and `enabled` of the entity, each alone.
5. A value of the source that no entry names follows the source: when the source file changes, the next spawn has the new value.
6. A change in an outer scene wins over a change of the same value in an inner one.
7. An entry that names an entity or a component that the source does not have gives one warning that names the instance, the entity and the component. The rest is spawned.
8. A component that was changed is read through the registry like any other, with the same warnings (REQ-SCENE-006, REQ-SCENE-014).
9. The changes are written in the fixed order of REQ-SCENE-017: saving a scene that was not changed writes the same bytes.

## Verification

Tests named `req_scene_020_*` in `vibe-scene`, on scenes with one and with two levels of instances. Criterion 5 changes the source between two spawns. Criterion 7 reads the warnings as values.

## Notes

Not part of this requirement: removing an entity of the source, adding a child to an entity of the source, and changing its parent or its tags. They are named in `docs/architecture/scene-features.md` when they are asked for.

Fields are set at the first level of the data of a component. A component whose data is not a map is replaced whole.

The transform of the instance itself is not a change: it is the transform of that entity.
