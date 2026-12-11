# REQ-SCENE-027: A registered component type has its binary encoding from the same registration

| Field | Value |
|---|---|
| ID | REQ-SCENE-027 |
| Area | Scene |
| Priority | High |
| Status | Proposed |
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
