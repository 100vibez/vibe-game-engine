# REQ-SCENE-027: A registered component type has its binary encoding from the same registration

| Field | Value |
|---|---|
| ID | REQ-SCENE-027 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

The component registry SHALL give, for each type that is registered once, both the reading from text and the binary encoding of the runtime scene.

## Rationale

Decision 4 of ADR-0011: the registry is the one place that knows how a type is read from text, written, encoded and put on an entity. The data of a component in a text scene is JSON without types. A compact encoding writes fields by position and cannot carry such data, so the build step has to read each component into its type and write the type. A game that had to register each type a second time for the binary form would forget one.

## Acceptance criteria

1. A type that is registered with `ComponentRegistry::register` is built into a runtime scene and read from it with no other registration.
2. A component that is read from text, encoded and decoded is written back as the same text as before.
3. A type that is registered to take missing fields from its default (`register_with_defaults`) is encoded with those fields filled in.
4. A component whose type is registered with a function of its own (`register_spawner`) is carried in the runtime scene as its text, and that function reads it at load.
5. A name that is registered as a setting of the scene is carried as its text, and `read_setting` reads it as before.
6. A field that names an entity (REQ-SCENE-022) is carried as the id and holds the entity after the load.
7. The pack names the encoding and its version.

## Verification

Tests named `req_scene_027_*` in `vibe-scene`: every built-in component and a test component of each kind of registration go through the encoding, and the text is compared.

## Notes

The first encoding is a compact `serde` encoding, as decision 3 of ADR-0011 says. The crate is chosen in the pull request that builds this, from a measurement with the component types of the engine, and its dependency is added under its own issue. The study names the candidates and one that is reported as no longer maintained.

The encoding is not fixed by this requirement. It is replaced when a measurement asks for it, and runtime scenes are built again (REQ-SCENE-029).

### As built (issue #459)

The registry encodes one component and puts an encoded component on an entity: criteria 2 to 6. **Open, so the status is `Accepted`:** criterion 1 in full and criterion 7. Both need the runtime scene and its pack, which REQ-SCENE-026 builds.

**The crate.** `postcard`, decided by the maintainer in issue #446 from the measurement there (option A). The dependency came with this issue, together with its first use, so that no crate is in the manifest without a use.

**The functions.** `ComponentRegistry::encode(name, data)` takes the data of a text scene and gives an `Encoded`: the data for the runtime scene, the fields of the data that the type does not have, and, when a type that has an encoding was carried as text, the reason. `ComponentRegistry::spawn_encoded(name, world, entity, data)` puts the component on an entity. The data is an `EncodedComponent`, which is `Binary` (bytes) or `Text` (JSON).

**The check.** Each component is encoded, read back from its bytes and written as text; the text has to be the text of the component before the encoding, and no byte may be left over. A component that does not pass is carried as the text of the scene, and the spawner of the type reads it at load as it reads a text scene. The check is for each component, not for each type: a type whose text leaves a field out when it is empty passes when no field is empty.

**`Material` today.** Six of its fields are left out of its text when they are empty, so a material is binary only when all six are set. Every other built-in component, and the two physics components, are binary.

**What is carried as text without a check:** a setting of the scene, and the data of a type that is registered with `register_spawner`.

**Problems.** A name that is not registered and data that the type cannot read are the problems that the spawner reports for a text scene (`SpawnProblem::UnknownComponent`, `SpawnProblem::InvalidData`). Bytes that the type cannot read, or that are longer than the component, are `InvalidData` at load.

**A field that names an entity** is in the bytes as its id. It is read only while the entities of a scene are known, as in a text scene. Since issue #466 the build step of REQ-SCENE-026 reads the field against the ids of the scene. That the field holds the entity after the load needs REQ-SCENE-028; until then criterion 6 is tested next to the code.

Tests: `crates/vibe-scene/tests/encoding.rs`, the tests of `crates/vibe-scene/src/registry/encoding.rs` (criterion 6), and `req_scene_027_*` in `crates/vibe-engine/tests/scene_components.rs` (the physics components).

### As built (issue #466)

Criterion 7: the bytes of a runtime scene begin with a header that names the encoding and its version (REQ-SCENE-026, "The bytes"). There is no pack yet (REQ-SCENE-026, criterion 1), so each runtime scene has the header.

A registered type is now built into a runtime scene with no other registration. **Still open:** reading it from a runtime scene into a world, which is REQ-SCENE-028. The status stays `Accepted` until then.

Test: `req_scene_027_the_bytes_name_the_encoding_and_its_version` in `crates/vibe-scene/tests/runtime_scene.rs`.

### As built (issue #479)

The last open part: a registered type is read from a runtime scene into a world with no other registration (criterion 1). `SceneSpawner::spawn_runtime` puts each encoded component on its entity through the registry. The tests of REQ-SCENE-028 compare the world with that of the text scene, for types of the engine, types of a game, a type that is carried as text (criterion 2), a type with a function of its own (criterion 4), a setting (criterion 5, with `RuntimeEntity::read_setting`) and a field that names an entity (criterion 6). All seven criteria are built, so the status is `Verified`.

### As built (issue #479, an instance from code)

The build step has a second check, for a component whose data has the id of an entity of the scene: the bytes have to give the same component as the text when the scene is spawned as an instance from code (REQ-SCENE-028, criterion 5). A component that does not pass is carried as text, with the reason in `BuiltScene::kept_as_text`. A type whose fields that name an entity are all `EntityRef` passes. A type that holds the id of an entity in a field of another kind does not, and is loaded more slowly.

