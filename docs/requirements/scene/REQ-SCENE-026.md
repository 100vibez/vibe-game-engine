# REQ-SCENE-026: A build step writes a runtime scene from a text scene

| Field | Value |
|---|---|
| ID | REQ-SCENE-026 |
| Area | Scene |
| Priority | High |
| Status | Accepted |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene`, `vibe-assets` |

## Requirement

The engine SHALL have a build step that makes, from a scene in text form, a runtime scene in an asset pack.

## Rationale

A game reads its scenes as JSON text today, also in a shipped build and on the web, where the text is built into the program. The study measured that a compact binary form decodes 7 to 8 times faster and is half the size when compressed. ADR-0011 decides two forms: text that people edit, and runtime data that a build step makes from it. The pack format exists (`.vpack`) and has a type for scenes, and nothing writes a scene into one.

## Acceptance criteria

1. A function of the engine takes the names of scenes, the sources of scenes (REQ-SCENE-018), a component registry and a place to write, and writes one pack with one runtime scene for each name.
2. A runtime scene is found in the pack by the name of its text scene.
3. A runtime scene has no instance. The entities of every source are in it, with the ids of REQ-SCENE-019, the changes of REQ-SCENE-020 applied and the references of REQ-SCENE-022 pointing at the derived ids. Loading it reads no other scene.
4. An entity that is not enabled, and every entity under it, is not in the runtime scene.
5. Each scene is checked as the spawner checks it. A scene that is not valid stops the build with the error of the spawner, and no pack is written in place of the one that was there.
6. What the spawner would give as a warning is returned by the build step as values: a component that is not registered, data that a type cannot read, a field that a type does not have, and a change that cannot be applied. A setting of the build step makes each of them an error.
7. The same input gives the same bytes: the same scenes, sources, registry and version of the engine.
8. The build step does not change a text scene.
9. A game calls the function with its own registry, so that its own component types are built. A program of the engine does the same for scenes that use only the types of the engine.

## Verification

Tests named `req_scene_026_*` in `vibe-scene`: a scene with instances, changes and references is built and the content of the pack is read back; a scene that is not valid; the warnings as values and as errors; two builds compared byte for byte.

## Notes

The build step is a function and not only a program, because the types of a game are known only to the game (criterion 9).

The data of assets (models, pictures) is not part of this requirement. A runtime scene names its assets as the text scene does. Assets in packs are line 7 of `docs/decisions/ADR-0013-assets.md` and get their own requirements.

Bounds and cells of entities are step 3.

The index of a pack is by GUID today. How a name finds its scene (criterion 2) is left to the design, together with the names with a GUID of line 7 of ADR-0013.

How a runtime scene is split into chunks is left to the design. One chunk for each scene is enough for this step.

### As built (issue #466)

The first part: the runtime scene and how it is built. **Open, so the status is `Accepted`:** the pack and the names in it (criteria 1, 2 and 9), "no pack is written in place of the one that was there" (criterion 5), and the setting that makes a warning an error (criterion 6). Loading a runtime scene into a world is REQ-SCENE-028.

**The types.** `RuntimeScene` of `vibe-scene` has the id and the name of the text scene and a list of `RuntimeEntity`. An entity has its id, name, parent, transform, tags and components. A component is a name and an `EncodedComponent` of REQ-SCENE-027. The description and the metadata of a text scene are not carried: nothing in a game reads them.

**Building.** `RuntimeScene::build(scene, sources, registry)` takes a scene document and gives a `BuiltScene`: the runtime scene, the warnings, and the components that are carried as text though their type has a binary encoding (`KeptAsText`, with the reason). It takes a document and not a name; the function that writes a pack reads the names.

- Instances are put in with the function that the spawner uses, so the ids, the changes and the references are those of the spawner (criterion 3).
- The scene is checked with the function that the spawner uses, and the entities are those that the spawner spawns (criteria 4 and 5).
- The warnings are `SpawnWarning` values. A test compares them with the warnings of the spawner for the same scene (criterion 6). A component that is not registered, or whose data its type cannot read, is not in the runtime scene.
- A field that names an entity is checked at build time: an id that no spawned entity of the scene has is a warning, as in the spawner.
- A setting of the scene is carried as its text, with the components of its entity.

**The bytes.** `RuntimeScene::to_bytes` writes a header and then the scene in the encoding. `RuntimeScene::from_bytes` reads it. The header is: the four bytes `VSCN`; the version of the form (`RUNTIME_SCENE_VERSION`, 32 bits, little-endian); the length of the name of the encoding in one byte and the name (`postcard`); the version of the encoding (32 bits). Bytes with another version or another encoding are refused with `SceneError::RuntimeScene`, and the text says to build the scene again. The header is not in the encoding, so that it can be read when the encoding changes.

**The same bytes (criterion 7).** Entities are in the order of the text scene, components in the order of their names, and the encoding has one way to write a value. A test builds a scene twice and compares the bytes.

Tests: `crates/vibe-scene/tests/runtime_scene.rs`.

