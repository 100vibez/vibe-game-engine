# REQ-SCENE-029: A runtime scene that was built for other types is refused

| Field | Value |
|---|---|
| ID | REQ-SCENE-029 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene`, `vibe-engine` |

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

### As built (issue #517)

All six criteria are built, so the status is `Verified`. The limit above is not closed; it is still the maintainer's to decide, and one more of the same kind is written below.

**The stamp** is `SceneStamp` in `crates/vibe-scene/src/stamp.rs`: the version of the runtime form, the name and the version of the encoding, and a list of `TypeStamp`, one for each component name that a scene uses, in the order of the names. A `TypeStamp` has the registered name and the names of the fields of the type in their order. `SceneStamp::of(registry, scenes)` makes it, and `SceneStamp::check(registry)` compares it with what the registry gives for the same names.

**The names of the fields** come from the type itself, with no other registration: `register` takes them from the `Deserialize` of the type, as the check of unknown fields does (REQ-SCENE-014). The fields are `None` for a name whose type does not give them: a setting of the scene, a type that is registered with a function of its own, and a type that is not a struct with named fields, such as `RigidBody`, which is one word.

**In the pack (criterion 1).** `build_scene_pack` writes the stamp into the pack as JSON, under the name `scenes.vstamp` (`SCENE_STAMP_NAME`), beside the scenes. It is JSON so that it is read when the encoding of the scenes changes. `ScenePackReport::stamp` has it too. A scene cannot have that name: `ScenePackError::ReservedName`. The pack format of `vibe-assets` did not change.

**Opening a pack (criteria 2 and 5).** `ScenePack::open_files(pack, index, registry)` and `ScenePack::open_bytes` read the stamp first and check it. Only an open `ScenePack` gives scenes, with `scene(name)`, so nothing of a pack that is refused is read or spawned. A pack without a stamp is not opened. No code reads the scenes of another stamp.

**The error (criterion 3)** is `PackedSceneError::Refused` with `SceneError::Stamp`. Its text names the first thing that differs and ends with "Build the scenes again". The order of the check is: the version of the form, the encoding, then each type in the order of the names; for a type, that the registry has the name, that both sides have named fields or both have none, then the first field that differs.

**A type that no scene uses (criterion 4)** is not in the stamp, so the same scenes give the same pack, byte for byte, whatever else the registry has.

**A pack that is cut short or changed (criterion 6).** The pack has a hash of its index, and of the bytes of each entry (REQ-ASSET-013). A test changes every byte of a pack and of its index in turn, and cuts both at every length. Of 1,588 such packs, 1,514 are refused; the other 74 give the scenes of the pack as it was written, so the byte that was changed is one that is not used. None gives another world.

**What the stamp does not see.** These are read as wrong values without an error, and need the decision of the limit above:

- a field that keeps its name and changes its type (the limit above);
- a type that is not a struct with named fields and changes, such as an enum whose variants change their order;
- a change inside the type of a field, such as a struct in a field that gets a field of its own.

**A runtime scene outside a pack** has no stamp. `RuntimeScene::from_bytes` checks the version of the form and the encoding only, as before. The check of the types is for a pack.

Not in this requirement: a game that loads its scenes from a pack (REQ-SCENE-031) uses `ScenePack`.

Tests: `req_scene_029_*` in `crates/vibe-engine/tests/scene_stamp.rs`.
