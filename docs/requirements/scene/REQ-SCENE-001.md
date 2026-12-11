# REQ-SCENE-001: A scene is validated before anything is spawned

| Field | Value |
|---|---|
| ID | REQ-SCENE-001 |
| Area | Scene |
| Priority | Critical |
| Status | Verified |
| Source | Finding #5, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-scene` |

## Requirement

Scene spawning SHALL validate the whole document first and SHALL leave the world unchanged when validation fails.

## Rationale

This describes the code before the change. The spawner creates entities and then resolves parents (`crates/vibe-scene/src/spawner.rs:102`). A scene with one dangling parent returns an error after its entities already exist.

## Acceptance criteria

1. Spawning a scene with a dangling parent reference returns an error and adds no entities to the world.
2. Spawning a scene with a parent cycle returns an error and adds no entities.
3. The error identifies the offending entity by id and name.
4. Spawning a scene in which two entities have the same id returns an error and adds no entities.

## Verification

Tests named `req_scene_001_*` in `crates/vibe-scene/tests/spawner.rs`. Each failing case counts the entities of the world after the spawn and reads the id and the name from the error: a dangling parent (criteria 1 and 3), a cycle of three entities and an entity that is its own parent (criteria 2 and 3), and an id that is used twice (criterion 4). Two more check that a disabled entity is validated like the others, and that a chain of 2000 parents is valid.

## Notes

Criterion 4 was added when the requirement was implemented, after the study of scenes (`devlog/research/study-scenes-and-large-worlds.md`) proposed it: with two entities of one id, the second took the place of the first in the `EntityIdMap` and the first stayed in the world with no id that leads to it.

The errors are `SceneError::DanglingParent`, `SceneError::ParentCycle` and `SceneError::DuplicateEntity`; each has the id and the name of the entity. For a cycle, the entity named is the first of the document that is its own ancestor.

The validation is in `crates/vibe-scene/src/validate.rs`. It does not use recursion, so the depth of a hierarchy has no limit.
