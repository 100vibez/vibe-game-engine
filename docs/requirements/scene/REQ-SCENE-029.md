# REQ-SCENE-029: A runtime scene that was built for other types is refused

| Field | Value |
|---|---|
| ID | REQ-SCENE-029 |
| Area | Scene |
| Priority | High |
| Status | Proposed |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

A runtime scene SHALL be loaded only by a program whose component types and encoding are those it was built with, and SHALL be refused with an error otherwise.

## Rationale

A compact encoding writes fields by position, without names. When a type gets a field, loses one or changes their order, old bytes are read as wrong values without an error. Decision 3 of ADR-0011: the runtime form is never migrated; it is built again. So a pack that does not fit the program has to be found before anything is spawned.

## Acceptance criteria

1. A pack carries a stamp: the version of the runtime form, the encoding and its version, and for each component type that its scenes use the registered name and the names of its fields in order.
2. Loading with a registry that gives another stamp is an error. Nothing is spawned.
3. The error names the first thing that differs, and says that the scenes have to be built again.
4. A type that the registry has and no scene of the pack uses does not change the stamp.
5. No code reads a runtime scene of an older stamp.
6. A pack that is cut short or changed after it was written is an error and not a wrong world, by the hashes that the pack has.

## Verification

Tests named `req_scene_029_*`: a pack is built with one test type and loaded with a type of the same name that has one more field, one field less, and two fields in the other order; a pack with one byte changed.

## Notes

**A limit to decide.** The stamp sees names of fields, not their types. A field that keeps its name and changes its type, for example from `u32` to `f32`, is not seen. The ways to close this are a version number that a game gives with the registration, or a stamp of the whole build of the program. The choice is the maintainer's.

The build step gives the same stamp (REQ-SCENE-030, criterion 2), so a changed type also builds the scenes again.

Part of this already holds through REQ-SCENE-026, for each runtime scene and not for a pack. The bytes of a runtime scene begin with the version of the runtime form, the encoding and the version of the encoding, and `RuntimeScene::from_bytes` refuses bytes where one of them is different (part of criteria 1 and 5). The names of the fields of each type, the check at load and the hashes of a pack do not exist yet.
