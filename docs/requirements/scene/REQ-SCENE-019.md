# REQ-SCENE-019: The id of an entity of an instance is derived, and is the same every time

| Field | Value |
|---|---|
| ID | REQ-SCENE-019 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #244; step 1 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

The id of an entity that comes from an instance SHALL be computed from the id of the instance and the id of the entity in the source, by a rule that does not change.

## Rationale

The id of an entity is what a parent, a change of an instance, the editor and a saved game use to name it. An entity of a source that is placed twice cannot keep the id of its file, because the two would be the same. An id that is made new at every load cannot be named by anything that is stored.

## Acceptance criteria

1. The id is the UUID of version 5 (RFC 9562) with the id of the instance as the namespace and the 16 bytes of the id in the source as the name.
2. Spawning the same scene two times, in two worlds, gives the same ids.
3. Two instances of one source give different ids for the same entity of the source.
4. For an instance inside an instance, the rule is applied at each level: the id of the inner instance is derived first, and it is the namespace for its entities.
5. An entity that is written in the scene itself, the instance included, keeps the id of the file.
6. The entity is found in the id map of the world by its derived id, and `EntityId` on the entity has it.
7. A function of `vibe-scene` gives the derived id for an instance id and a list of source ids, without spawning.

## Verification

Tests named `req_scene_019_*` in `vibe-scene`. One test compares the function with ids that were computed by hand from the rule and are written in the test, so that a change of the rule fails. The others spawn and compare ids.

## Notes

The rule is stated so that a tool outside the engine can compute the same id.

UUID version 5 needs the feature `v5` of the `uuid` crate. The root `Cargo.toml` is a shared file, so that line is changed under its own issue.

Decision 5 of ADR-0011.

### As built (issue #424)

Criterion 7 is `vibe_scene::derived_id(instance, &[source ids])`. The list is the way to the entity, from the outside in: for an entity of an instance inside the source, the id of that inner instance and then the id of the entity, each as written in its own file. With an empty list the result is the instance id.

The ids in the test of the rule were computed outside the engine with SHA-1 over the 16 bytes of the namespace and the 16 bytes of the name.

Tests: `crates/vibe-scene/tests/instances/ids.rs`.
